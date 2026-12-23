# SOUNDNESS.md — Tekmerion's trust boundary

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Date:** 2026-12-19
- **Status of this document:** an internal statement of the trust base, written to the standard
  AWS sets in `s2n-bignum/SOUNDNESS.md`. It is **not** an external audit, and it does not claim
  that Tekmerion has been independently reviewed.

The construction pipeline is untrusted by design. The logical authority for every accepted answer
is the HOL Light kernel. This document says, as precisely as the tree allows, what is checked, what
is merely trusted, and what remains open.

---

## 1. What "accepted" means

An answer is **accepted** when the official s2n-bignum-bench evaluator writes exactly `OK` for the
task. `OK` has a narrow meaning:

> the proof was accepted by the benchmark's declared environment, under its declared trust base.

It does **not** mean "proved from an empty base". The benchmark's shared prefix (`ml_files` /
`setup.ml`) is inlined with many upstream proofs replaced by `CHEAT_TAC`; the prefix runs before the
evaluator's timed `prove`, so the `axioms()` before/after comparison does not see the axioms it
introduces. See §5.1. `README.md` states the same caveat.

The assurance the repository actually maintains is the four-axis split:

| Axis | What it measures | Where |
| --- | --- | --- |
| Official acceptance | the evaluator's `OK` | `research/axis-a/coverage.csv` |
| No target-specific cheat | the per-theorem axiom audit (no target `…_CORE_CORRECT` reached) | `research/receipts/xcii21-axiom-mask-audit.md` |
| Dependency-closed replay | a genuine pinned upstream session, axiom mask `[1,2,3]`, `nhyps=0`, `nfrees=0` | `research/receipts/xcii25-dependency-closed-replay.json` |
| Construction provenance | `generated` / `transplanted`, per obligation | `research/axis-a/coverage.csv`, `madd-obligations.json` |

No one axis substitutes for another, and a number from one axis is never reported as a number from
another.

---

## 2. The trusted base

| Component | What is trusted | Evidence |
| --- | --- | --- |
| HOL Light kernel | the stamped kernel at `.bench/hol-light-stamp3` is the only authority that builds a `thm`; it is pinned and not rebuilt during a capture | `tools/capture_emitted.sh:52`; `research/sealed/frozen.json` |
| Axiom set | `ETA_AX`, `SELECT_AX`, `INFINITY_AX` (mask `[1,2,3]`) for dependency-closed replay | `xcii25-dependency-closed-replay.json` |
| ISA semantics | the pinned s2n-bignum ARM/x86 proof libraries (`base.ml`, `x86.ml`) and `define_from_elf` / `define_trimmed` for the object | `.bench/s2n-bignum`; `research/receipts/ix76-disassembler-and-identity.md` |
| Specification | the benchmark problem-set `query`, or an approved external statement; its canonical conclusion digest is bound in `research/axis-a/expected-statements.csv` | `xcii323-strict-dryrun.md` §5 |
| Object binding | the compiled object's SHA-256, recorded independently of the proof | `research/axis-a/artifact-bindings.csv` |
| Evaluator | the benchmark's judge (`assess_answer.py` / `combine-answer-and-setup.py`) and its verdict vocabulary (`OK`, `FAIL`, `CHEATING`, `ERROR`, `TIMEOUT`) | `research/receipts/environment-gate.md` §F3 |
| Toolchain | the pinned OCaml/opam switch and the Rust compiler that built the emitter; the emitted proof is OCaml source | `research/sealed/frozen.json` (`toolchain`, `engine_binaries`) |

The kernel, the ISA model, the specification and the evaluator are **assumptions**, not things
Tekmerion proves. A defect in any of them is outside the boundary below.

---

## 3. What is checked by Tekmerion

1. **Kernel acceptance.** The emitted proof is applied to the goal; a `thm` with the stated
   conclusion is required. The constructor cannot mint a theorem.
2. **Dependency closure.** The accepted artifact is replayed in the genuine pinned s2n-bignum
   session (no benchmark cheat prefix). Admission requires `PASS`, axiom mask `[1,2,3]`,
   `nhyps = 0`, `nfrees = 0`. Current headline: **279/279** accepted rows carry
   `dependency_closed = yes` in the current evidence dimensions. The historical XCII.25
   genuine-session replay covers **255/255** of the prior accepted rows (XCII.314/321;
   `reused 82 / re_run 173`); 23 post-256 rows were admitted through official-eval `OK` +
   dependency-closed replay and the 256th (`x86.bignum_madd`) is a sealed `CheckedVerdict`.
3. **Artifact binding.** The object the proof is about is identified by SHA-256 in an independent
   CSV, and the replay records the artifact digest.
4. **Statement binding.** Where present, `expected-statements.csv` binds the canonical conclusion
   digest, derived from the specification rather than from the candidate.
5. **Strict certificate records.** `--certificates-out` writes a ledger; `strict_endpoint.py`
   counts only `strict-closed` records and requires a noop control that produces `strict-failed`.
   Since XCII.332 the endpoint also reports the **construction breakdown**
   (`discovered` / `certified-template` / `templated`). The committed `muladd10` dry run is
   `certified-template=2, templated=4, discovered=0`; the `forward-fold` label is corrected in
   `xcii323-strict-dryrun.md` §10.
6. **Identity lifecycle.** Re-emissions that change an artifact's bytes are recorded as
   identity-rebinding events; the historical replay rows are preserved. The evidence table is
   rebound to the accepted identities in `xcii329-evidence-rebind.md` §14; after the XCII.364
   repairs, the `currently_reproducible` split for the historical 255-row pass is **211 yes /
   44 no / 0 unknown** (`xcii364-evidence-repairs.md` §8.3). On the current 279-row evidence
   dimensions `currently_reproducible` is **233 yes / 46 no / 0 unknown**.
7. **Template provenance.** The template map `research/axis-a/template-provenance.json`
   classifies **81** emitter/template strings and functions (77 constants + 4 dynamic
   templates, plus 8 related lemma source groups) by introducing commit and origin
   exposure: **44 consulted-proof-derived**, **31 pre-lock-unknown**, **3
   pre-lock-local-source**, **3 post-lock-no-human-proof-recorded**, **0
   unknown-needs-review**; 21 emit proof-local helper names. All seven tagged Rust
   files carry source comments and all seven construction records carry the additive
   `template_provenance` tag. The row view matches 108 of 279 accepted rows (83
   consulted, 5 mixed, 1 post-lock, 1 local-source, 18 pre-lock-unknown) and
   classifies the other 171 rows from their committed construction receipt, source
   route and read-only git history: **24 consulted-proof-derived** and **147
   pre-lock-unknown** (all 171 pre-lock; 0 unresolved; 0 remaining
   `unknown-needs-review`). This is an origin classification, not an independence
   or self-containment claim (T11.119.6 / XCII.770; T11.120.4 / XCII.774).
8. **Mutation-survivor kernel check.** All nine XCII.747 `cmul` dev-row
   fast-search survivors were re-emitted and run through the sealed
   kernel/adjudicator with per-mutant `attempt_budget=1`: **0/9 closed**
   (kernel rc=5 `TacticException`, adjudicator rc=1). The committed row query
   uses the legacy guard `a < 2 EXP 320`, while the current frozen emitter and
   `tools/bridge_cmul.ml` require `a < p_cmul_dev_n6`; the archived XCII.716
   emitter emits different answers (447,958–447,961 B vs the historical
   409,816 B) and the kernel rejects them (`RAND_CONV: Not a combination` or
   the guard requirement). The survivors remain defect-ledger entries; no
   equivalence beyond the stated row/precondition is claimed (T11.119.7 /
   XCII.771).
9. **Sampled mutation harness.** A deterministic stratified sample of 48 of the
   246 self-contained accepted rows (35 strata; 33 pending-repair rows excluded)
   received 96/96 refused statement mutants and, on 6 ARM rows supported by the
   bounded straight-line concrete model, 309 instruction mutants with 293 killed
   and 16 explicit survivors (293/309); 42 rows were honestly blocked (27 x86
   architecture-unsupported, 15 ARM mnemonic/model-unsupported) and excluded
   from the denominator. The oracle is not a proof (`proves_correct=false`); no
   kernel/emission/sealed/capture or coverage/admission claim is made
   (T11.119.8 / XCII.772).
10. **Attempt-2 final memory run.** One OTS-preregistered final re-execution at
the host-safe 23G cap (28G blocked by the 3× rule at ~70.4 GiB available) gave
**no verdict: resource limit**: cgroup peak 22.8246 GiB with `oom_kill=0`,
but `RLIMIT_AS=23G` aborted the kernel rc=134 (`allocation failure during minor
GC`), adjudicator rc=1. The 1 s RSS curve climbed to ~24.5 GB decimal by
~101 s then plateaued; no retry and no coverage/admission/reserve change
(T11.120.1 / XCII.773).
11. **Answer self-containment.** The 279 accepted answers are checked by a static fail-closed
   scanner against the public query and committed allowlist for proof-local bindings and
   prohibited constructs, and the condition is a permanent admission gate (XCII.747/XCII.755;
   decisions `0015` and `0016`). The official ledger remains **279/898**; the strict
   self-containment admission status reports **246 self-contained accepted + 33 pending repair**
   (12 distinct unbound identifiers, 37 occurrences; `mmlemma`/`swlemma` traced to
   hand-written/ported emitter templates with harness-supplied bindings, and the ARM harness
   line recorded as an evidence gap; `research/axis-a/self-containment-admission-status.json`).
   The fail-closed gate applies to all 279 existing accepted rows and unbound/pending-repair
   rows cannot pass strict admission (XCII.767/T11.119.4). Those 33 rows remain in the ledger
   pending repair/removal review with no coverage edit. A deterministic no-prefix replay matrix
   verified committed evidence for all 279 rows and re-executed a bounded 11-row subset
   (8 pass, 3 unbound); the other 268 rows are explicitly evidence-derived, not freshly re-run.
12. **Third headline — post-lock clean-provenance self-contained accepted rows.**
   Separate from the 279/898 historical accepted ledger, the 246 strict self-contained
   accepted + 33 pending repair status, and any independent-construction claim (none),
   **1** accepted row (`x86.bignum_deamont_p256_alt`) is built after the decision-0002
   lock (construction receipt commit strictly after `2026-12-16T10:42:19Z`) with origin
   exposure exactly `post-lock-no-human-proof-recorded` (no consulted/mixed/unknown
   provenance; every matched template records `human_proof_consulted=no`) and a
   strictly self-contained answer; its construction record retains the
   reserve-spent/public-diagnostic `development-exposed` label with
   `human_proof_consulted=no` (not human-proof consultation, not sealed or independent).
   The 2 other post-lock rows (`deamont_p384`, `deamont_p384_alt`) are excluded for
   mixed/consulted-proof-derived provenance. Rule, included row and exclusions:
   `research/axis-a/clean-provenance-status.{json,md}` (T11.120.5 / XCII.774). This is
   the goal metric to grow.

---

## 4. What is not checked

| Not checked | Consequence |
| --- | --- |
| **The Rust emitter/checker is not verified.** It is an untrusted constructor. | A bug can make it refuse, emit a non-proof, or emit a wrong proof — the kernel rejects the last case. It cannot make the kernel accept a false theorem, but it can waste work or mis-report provenance. |
| **The benchmark's `ml_files` prefix is cheated.** | `OK` is valid under the declared environment, not from an empty base. Dependency-closed replay is the stronger claim and is reported separately. |
| **The evaluator's `axioms()` check is incomplete.** | A target-specific `…_CORE_CORRECT` proved by `CHEAT_TAC` in the setup prefix can yield `OK` without the before/after check firing (§5.1). |
| **Freeze egress is unverified.** | `research/sealed/frozen.json` pins bytes and says `egress: unverified`; a frozen engine is not a sandbox. |
| **Residual-directed discovery (DSFB) / FRF / Gemel are untrusted heuristics.** | They may propose invariants or diagnoses; they cannot change a kernel verdict. Their causal benefit is not established (XCII.289 was negative; the discovered column is 1). |
| **The benchmark's judge and the ISA models.** | Trusted as assumptions. |
| **The executing Rust checker vs the abstract Lean soundness.** | `verification/tnps` proves `Cert.checked_sound` and `Cert.theorem1` for the abstract TNPS logic (Lean 4 core, no mathlib). The refinement of the **executing** Rust checker is open (T11.53.4 / T11.54.7.1), conditional on assumptions A1–A11 and G3. |
| **A sealed independent evaluation.** | Cumulative reserve spend is **8** (reserve1 4 refused at the classifier; reserve2 3 emitted and later admitted as development-exposed rows; reserve3 attempt 1 voided append-only and attempt 2 capped at 2G before a kernel verdict; the XCII.766 attempt-2 re-execution after resource fault was capped at the 6G cgroup RSS cap, `outcome_class=capped`, with no kernel verdict), leaving **32 active** protected tasks. Under the v4 witness rule **5 are witness-eligible / 4 currently eligible / 29 v4-ineligible** in the 33-id contract universe (XCII.751); no spend occurs without a separately preregistered run under the sequential-stopping and attempt-budget protocols (XCII.758/XCII.759). No sealed independent-evaluation claim exists and the attempt budget is exhausted. |
| **Mathematical-state snapshot prototype.** | Content-addressed layering with a fail-closed creation/restore trust fence and proof-carrying transitions (XCII.757). Prototype only: there is no HOL kernel-state serialization or theorem-value marshaling, and the synthetic fixture restore/cold ratio is about 0.99 (no meaningful speedup claimed). |
| **Pipeline red-teaming and mutation harness.** | Bounded tooling evidence, not kernel soundness: the pipeline red-team suite refuses **109/109** attacks across seven categories (XCII.761); the cmul instruction-mutation harness kills **91/100** mutants with 9 recorded survivors, the kernel/adjudicator subset **5/5**, and statement weakening **2/2** (XCII.731/XCII.747). A survivor is not proved equivalent. |
| **Proof-access lock.** | Owner-level filesystem permissions (mode 000) on human-proof roots with a mandatory exposure log (XCII.684; decision 0002 addendum). It is not mandatory access control; a deliberate `chmod` or copy outside the roots is an override. The real tree is locked and the committed exposure log has 0 records. |

---

## 5. Known findings and disclosures

### 5.1 The setup-prefix `axioms()` gap

The evaluator records `axioms()` only around the timed `prove` call. The inlined setup prefix runs
before `axioms_before` is taken and contains upstream proofs replaced by `CHEAT_TAC`. A proof that
merely applies one of those setup theorems creates no new axiom during the timed call, so the check
reports `OK` even though the applied lemma is not established in the intended trust base.

Concrete case: the six ARM non-`alt` Montgomery tasks
(`arm.bignum_{montmul,montsqr}_{p256,p384,p521}`) were once reported `OK` via
`ARM_SUB_LIST_OF_MC_TAC BIGNUM_…_CORE_CORRECT`, where the core theorem is a `CHEAT_TAC` line of
the setup prefix. They were **removed from the accepted count**; the route is disabled. The
per-theorem axiom audit (XCII.21) is the stronger check: it resolves the final theorem's own
axiom-dependency mask, not the session-wide `axioms()`.

Two fixes are available and are described in
`research/receipts/xcii21-axiom-mask-audit.md` §7: (1) require the final theorem's own mask to be
contained in the intended trust base; (2) at minimum, refuse an answer whose mask reaches a
target-specific setup `CHEAT_TAC`. The note to the maintainers is published as
`research/disclosures/setup-prefix-axiom-gap.md`; it was **not** sent through an external channel
by this repository.

### 5.2 The other disclosures

- **Sealed-target probe exposure.** Before the no-probe rule, the engine was run on all 12 sealed
  targets; the diagnostics are disclosed in `research/protocols/tekmerion-sealed.md` §13.
- **Upstream-proof read status.** The `x86.bignum_muladd10` human proof was read during XCII.324
  and XCII.327 (an exposed task). Therefore the sealed `arm.bignum_muladd10` result is **cross-ISA
  transfer**, not blind discovery; Pilot A is exposure-disclosed, and Pilot B must use disjoint
  ops. Recorded in §14.
- **Construction provenance.** 44 of the 279 accepted rows are transplanted; 235 are generated.
  Templates and ports are labelled as such; `generated` is not "synthesised from the
  specification".

### 5.3 Reserve state, OTS anchors and acceptance gates

- **Reserve state (XCII.748–XCII.759).** Cumulative spend is **8** (reserve1 4
  refused at the classifier; reserve2 3 emitted and later admitted as
  development-exposed rows in XCII.681/XCII.682; reserve3 attempt 2 on
  `arm.bignum_tomont_p384` emitted one answer under the post-XCII.748 frozen engine
  but its single permitted cold kernel replay hit the preregistered 2G cap,
  `outcome_class=capped`, and the XCII.766 attempt-2 kernel re-execution after
  resource fault hit the 6G cgroup RSS cap (`outcome_class=capped`, no kernel
  verdict), after attempt 1 was voided append-only at routing),
  leaving **32 active** protected tasks. Under the v4 witness rule the 33-id
  contract universe reports **5 witness-eligible / 4 currently eligible / 29
  v4-ineligible** (the spent `arm.bignum_tomont_p384` is `spent_excluded`;
  XCII.751). No spend occurs without a separately preregistered run under the
  sequential-stopping and attempt-budget protocols (XCII.758/XCII.759).
- **OTS status (XCII.753).** 23 committed anchors: 2 originally Bitcoin-block
  attested, 14 gained upgraded Bitcoin-block attestations, and 7 remain
  calendar-only pending (`sealed-reserve-v4.json.ots`,
  `sealed-reserve-v5.json.ots`,
  `research/sealed/reserve3/attempt2/preregistration.json.ots`,
  `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots`,
`research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots`,
  `research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots`,
  `research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots`,
  `research/sealed/reserve3/void-attempt1.json.ots`). Pending proofs are not
  confirmed timestamps; original `.ots` files are immutable and two historical
  target-digest mismatches are reported, not edited.
- **Acceptance gates and tooling.** The answer self-containment gate (XCII.755),
  the existing-row strict status/gate (246 self-contained accepted + 33 pending
  repair; official ledger unchanged at 279/898; XCII.767/T11.119.4),
  default-deny proof access (XCII.684), shape-tested/witness reserve selection
  (XCII.684/XCII.751) and the fail-closed evidence resolver (XCII.347) are
  admission controls; the pipeline red-team suite (109/109 refused; XCII.761),
  the append-only engine prediction log and calibration report (2/2 prospective;
  XCII.762), the receipt quality lint (XCII.754) and the linear-bound certificate
  prototype (XCII.756) are bounded tooling evidence, not soundness proofs. The
  executable Rust⇒Lean refinement remains conditional on A1–A11 and G3.

---

## 6. Reproduction

```console
$ python3 tools/evidence_dimensions.py --audit research/receipts/xcii329-accepted-identity-audit.json
$ python3 tools/strict_endpoint.py --self-test
$ python3 tools/strict_endpoint.py --target x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --ledger research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json \
    --control-ledger research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen.json && cmp research/sealed/frozen.json /tmp/frozen.json
$ tools/cap.sh 16G -- cargo test --offline --test xcii228_sealed_freeze
```

The dependency-closed replay and the official evaluator require a HOL run and are not reproduced by
this document.

---

## 7. Open work that would strengthen this boundary

1. **Executable refinement.** Prove a concrete pure Rust checker fragment against its
   specification (T11.53.4 / T11.54.7.1). The abstract Lean theorems are not a theorem about the
   executing binary. XCII.627 states the refinement under explicit assumptions A2/A4/A6 and
   records three concrete Rust-vs-Lean divergences (forward reference, trailing space, `d 0`),
   which XCII.651 fixed and re-ran to zero; the executable refinement remains conditional on
   assumptions A1–A11 and G3.
2. **Obligation-local certificate adjudication.** The current ledger broadcasts one whole-answer
   observation to every record; local transcripts and local controls are required before a
   discovered-invariant count is meaningful (T11.54.2.2/.3).
3. **A current-evidence resolver.** Fold identity-rebinding events and reject conflicting or stale
   records (T11.54.2.5).
4. **G2 — independent re-checking.** Replay the upstream corpus in a second kernel (Candle is the
   reference implementation) (T11.54.7.4).
5. **Egress.** Verify the frozen engine's egress, not only its byte identity.
6. **Relational properties.** Constant-time and equivalence proofs are outside the current
   functional-correctness boundary and are the benchmark authors' stated next axis
   (T11.54.9.5).

---

## 8. Residual statement

> Given the pinned HOL Light kernel, the pinned ISA models, the stated specification and the
> declared benchmark environment, every answer counted as **dependency-closed** is a kernel-checked
> theorem of that specification with axiom mask `[1,2,3]`, `nhyps=0` and `nfrees=0`, replayed on the
> exact bytes that are bound to the object and (where present) the statement. The constructor is
> untrusted; the evidence lifecycle is audited; the executing checker refinement, the benchmark
> prefix's `CHEAT_TAC`, and the sealed generalisation claim remain open and are stated above.

---

## 9. Constructor, checker, and admission manager are three different trust surfaces

A single phrase like "the Rust code is unverified" hides three distinct failure modes. They are
listed separately because their consequences are not the same.

| Component | Binaries / tools | Failure mode | Consequence | Current assurance |
| --- | --- | --- | --- | --- |
| **Constructor** | `emit`, `emit_x86` | emits a malformed, incomplete, or wrong proof | the kernel rejects it; no false theorem is admitted | unverified by design; the kernel is the authority |
| **Checker / adjudicator** | `capture_outcome`, `adjudicate` | classifies a failed proof as `Closed`/accepted (a false Accept) | a false theorem can be admitted | unverified; constrained by the structured verdict, the `[1,2,3]` mask, `nhyps=0` and `nfrees=0`, but not proved |
| **Admission manager** | `current_evidence.py`, `evidence_dimensions.py`, `strict_endpoint.py`, `freeze_sealed_engine.py`, `answer_self_containment.py`, `proof_access.py` | keeps/counts evidence that should be rejected (fail-open) | a false **assurance claim** can be made even with a sound kernel | being hardened: resolver fail-closed (XCII.347), endpoint requires a firing control (XCII.287/332), freeze is a byte pin with `egress: unverified`, evidence-bundle roles bound to manifest anchors (XCII.454), post-baseline commit claims audited in CI (XCII.458/459), self-containment admission gate (XCII.755), default-deny proof-access lock (XCII.684), snapshot creation/restore trust fence (XCII.757) |

The soundness target therefore has two halves, not one:

\[
\operatorname{check}(b,s,c)=\mathrm{Accept}\Rightarrow\operatorname{Valid}(b,s)
\qquad\text{and}\qquad
\operatorname{admit}(e)=\mathrm{Keep}\Rightarrow e\ \text{is valid evidence}.
\]

A constructor defect is the least dangerous: the kernel is the final authority. An
admission-manager defect is the most dangerous, because it can turn a rejected or stale proof into a
published claim while every kernel run was sound. The XCII.325–326 strict-flag census (204 records
marked strict without a strict contract) and the XCII.347 resolver fail-open are examples of the
third row, and both were corrected rather than argued away.

The `--require-resolver` path in `evidence_dimensions.py` now refuses an audit that disagrees with
the resolver fold, so a stale intermediate audit cannot be consumed. The remaining items are the
executable refinement of the checker (T11.55.8.2) and a physical read barrier for the sealed run
(T11.55.6.3); the freeze pins bytes but does not confine reads, and the default-deny proof-access
lock is an owner-level permission control rather than that physical barrier.
