# Prior-art audit

**Method.** I cloned `awslabs/s2n-bignum`, `kings-crown/s2n-bignum-bench`,
`hol-light-family/TacticTrace`, and fetched `jrh13/hol-light/fusion.ml` over the network,
then measured rather than trusted. Repository facts are at the commits listed in
`sources.md`. Literature facts are from the arXiv API and the pages cited there. Where I
could not check something, it says so.

The rule I applied: a mechanism is only `PLAUSIBLY_NOVEL` if I searched for its nearest
neighbours and can name them. "I did not find it" is not evidence; "here is what I found
instead, and why it is different" is.

---

## A. Verified repository facts

| Fact | Value | How checked |
|---|---|---|
| HOL Light kernel file | `fusion.ml` = 680 lines, **400** non-blank non-comment | `wc -l`, `grep -vE '^\s*$|^\s*\(\*'` |
| Kernel primitives | 10: `REFL TRANS MK_COMB ABS BETA ASSUME EQ_MP DEDUCT_ANTISYM_RULE INST_TYPE INST` | `grep -nE '^\s*(let\|and)\s+(...)'` |
| Axiom introducer | `new_axiom` (l. 575), `new_basic_type_definition` (l. 617) | grep |
| s2n-bignum kernel claim | "~400 lines ... 10 primitive inference rules and 3 axioms" | `SOUNDNESS.md` |
| `bignum_inv_p25519` proof | `arm` 3,624 lines / 3,346 code; `x86` 4,617 / 4,090 (commit `1d097f6`) | `wc -l`, comment-stripped count |
| Its theorem structure | correctness at l. 3315; `_SAFE` at 3540; `_SUBROUTINE_SAFE` at 3590 | grep |
| Proof corpus size | 723 `.ml` proof files (arm + x86 proofs dirs) | `ls | wc -l` |
| Object-byte digest checks | **none** in `tools/`, `Makefile`, `arm/Makefile` | `grep -rniE 'sha256|md5|digest|checksum|watermark'` |
| Benchmark tasks | v1.0 2,301; v1.1 2,622 | leaderboard `README.md` |
| Category split (v1.1) | generic 686, program_state 601, FC-arm 463, FC-x86 435, bit_vector 437 | leaderboard `README.md` |
| Cheating oracle | `axioms()` before vs after; verdicts `OK/FAIL/CHEATING/ERROR/TIMEOUT/SYNTAX_ERROR` | `assess_answer.py`, `combine-answer-and-setup.py` |
| Baseline prompt | single query, THEN-form, 3 few-shot examples, no feedback | `prompt-basic.txt` |
| Trace record fields | `{definition_line_number, user_line_number, goal_before, goals_after, num_subgoals}` | `exportTrace.ml` |
| Trace failure policy | "a proof that fails writes no traces" | `TacticTrace/README.md` |
| Trace sampling | 20 records, 5 buckets by subgoal count, longest-first tie-break | `exportTrace.ml` |
| Leaderboard state | 0 issues, 0 forks, no `results.json` on `master`, last push 2026-09-25 | GitHub API |

Three of these contradict the brief and are material: the FC floor of zero, the absent
failure traces, and the `2,633` line count that does not reproduce.

---

## B. Benchmark results as published

| Arm | Result | Source |
|---|---|---|
| GPT-5.3-Codex (xhigh), one attempt, query-only | **6.35%** of 2,301 | NeurIPS 2026 abstract |
| GPT-5.3-Codex (high), five attempts + execution feedback | **10.26%** | same |
| All original baselines, functional correctness | **0 / 864** | same |
| v1.1 (2,622), functional correctness | **5** successes, Grok 4.6, all smallest tasks | same |

Unverified by me: the per-category leaderboard rows, because `results.json` is not on
`master` and the site renders client-side.

---

## C. Mechanism-by-mechanism audit of the brief

Classification follows the brief's own taxonomy.

### M1 · Cross-logic acceptance — `KNOWN_COMBINATION`

Prior art: OpenTheory (HOL-family interchange), hol2dk (HOL Light → Dedukti → Rocq/Matita),
Candle (verified HOL kernel), cake_lpr (verified LRAT checker), Metamath's multiple
checkers. The CVE does not make cross-logic acceptance new; it makes *rule-level diversity*
non-optional.

What is unverified: coupling dual acceptance to **artifact digests with automatic
revocation**, and reporting it as an acceptance *criterion* rather than an audit. That is
`UNVERIFIED_COMBINATION`. The bridge is also a trust surface — if it is unverified code it
can be the attack, so it must emit a checkable interpretation or be verified.

### M2 · Differential kernel fuzzing — `PLAUSIBLY_NOVEL` (narrowly)

Prior art: differential testing is routine for compilers (arm-tv found 40 LLVM AArch64
miscompilations); Metamath checkers are differential-tested informally.

The specific, defensible target: **definitional** differential fuzzing — ill-typed nested
inductive declarations and projection-mismatch values — scored by **refusal-site mutation
score**. The CVE's PoC is Docker-reproducible, so the positive control already exists. I
found no published definitional differential fuzzer for proof kernels.

Correction to the brief: fuzzing *inference rules* would have missed this bug. The bug was
in `add_inductive`.

### M3 · ISA model court — `EXISTING` (co-simulation), `UNVERIFIED_COMBINATION` (the rest)

s2n-bignum's CI already co-simulates the formal model against an independent backend,
covering reg/reg forms and several addressing modes. LNSym co-simulates Arm; Islaris checks
against Sail models; arm-tv compares hand and derived semantics.

Genuine deltas: per-instruction **digest binding** so a model change revokes proofs;
a **vendor-derived** (Sail/ASL) third leg; **mutation controls** proving the court can fail;
and coverage accounting restricted to instructions the target kernels use. Do not claim the
court.

### M4 · Certified algebra at object-code scale — `KNOWN_COMBINATION`

Cadical/LRAT in HOL Light, Jazzline inside Jasmin, `bv_decide` in Lean. The delta is
applying it beneath object-code proofs to shrink hand scripts. Legitimate, not novel as a
mechanism.

### M5 · Forecast-residual calibration (R3) — `UNVERIFIED_COMBINATION`, and cheap

The field predicts the next *tactic* (ReProver, HTPS, tactic-prediction benchmarks) or
scores a *state* with a value function. I found no system that asks a proposer to predict
the **resulting goal state** and scores the structural error against the observed one.

This is the sharpest unexploited idea in the brief because `TacticTrace` already emits
`goal_before` and `goals_after`. R3 costs a prompt and a diff.

### M6 · Envelope pruning / doomed branches — `KNOWN_COMBINATION` (algorithm), `PLAUSIBLY_NOVEL` (labels)

Prior art: learned search guidance, clause selection (ENIGMA), value functions, timeout
prediction. The algorithm is not novel.

The novel artefact is a **ground-truth failure label from kernel failure events** on an
industrial machine-code corpus. That label is exact **for two classes only** — a tactic
application that raised, and an attempt that terminated without a proof. A *search-exhausted
branch* (abandoned with no exception, e.g. swallowed by `TRY`/`ORELSE`, or pruned by a
budget) is **not** kernel ground truth: it is derived downstream from the event stream and
the search policy, and any agreement rate for it is reported separately and never pooled
with the exact classes (see `research/02-EXPERIMENTS.md` E1).

### M7 · Per-motif trust fusion (HRET) — `EXISTING`

Portfolio and algorithm-selection literature (SATzilla, MaLARea, ENIGMA) already weights
provers by predicted performance per problem class. "Per motif" is a refactor of the
conditioning variable. Low novelty; useful engineering.

### M8 · Retroactive credit (TMTR) — `EXISTING`

Credit assignment and hindsight relabelling are standard in RL and in MCTS backup. Re-scoring
near-misses is a known technique. Do not lead with this.

### M9 · Causal lemma synthesis (DSCD) — `EXISTING` (mechanism), delta in conditioning

Prior art: QuickSpec (conjecture generation with testing, in the Haskell/Isabelle
ecosystem), HR, CVC, AProS, template-based conjecturing. Lemma *yield* is not a new
scoreboard.

The delta is selecting which lemma to conjecture from a **residual signature**, and
measuring reuse. That is worth doing; it is not a new field.

### M10 · Endoductive scheduling — `KNOWN_COMBINATION`

Explore/amplify/discriminate/falsify is bandit-style experiment selection with new names.
The measurable claim — beating best-first and MCTS at equal kernel-call budget — is fine
and falsifiable. Just do not call the classes novel.

### M11 · Residual-driven proof repair — heavily occupied

CAPRI (Isabelle, 2026) measures contract-aware repair with an independent edit-contract
checker: 138/180 valid repairs, 32/36 frozen iterative, and it *catches* proof repairs that
modified protected text. VerusWeave (75–85% focused, 29–47% module-wide). TopoVerus
(61.6/72.2 Safe-Pass@1/@3). APRIL (260k supervised tuples). Baldur (whole-proof generation
plus repair). Ringer et al. for type-level repair.

Re-scope to *ISA-model-induced* breakage of machine-code proofs, which I did not find
measured.

### M12 · Per-artefact translation validation for Rust — `EXISTING` pieces, hard target

seL4 for gcc; arm-tv for LLVM's AArch64 backend; Alive2; RefinedRust; Aeneas; Corten. The
unclosed step is landing rustc output as a **kernel-checked** refinement theorem at a named
release digest. Real, valuable, expensive. Do not put it in a gate.

### M13 · Speculative constant time on object code — `PLAUSIBLY_NOVEL`, expensive

s2n-bignum proves sequential constant time on object code and explicitly excludes
speculation (`SOUNDNESS.md` B3). Jasmin proves speculative CT at source plus one compiler
pass. The gap is real. The blocker is that a speculative non-interference proof needs a
formal hardware–software contract; that is a research programme, not a phase.

### M14 · Proofs as revocable evidence — `KNOWN_COMBINATION` (idea), `PLAUSIBLY_NOVEL` (measurement)

Necula's proof-carrying code binds a certificate to a binary; SBOM/SLSA bind attestations to
artefacts; ETP binds test evidence. Binding a *derivation tree* to digests and revoking on
change is a composition of known ideas.

What I did not find published: **revocation precision/recall under semantically-neutral
versus semantic change**, and the typed distinction between "no longer true", "no longer
about these bytes", and "accepted by a different checker binary". See the crate in `src/`.

### M15 · Self-application — `KNOWN_COMBINATION`

Refusal-site mutation testing is published (arXiv 2608.26183). Its most valuable content is
the self-critique: every number self-measured over a closed loop of the author's own
repositories, stated as the paper's credibility rather than a caveat. Tekmerion will face
the same objection and should answer it the same way — by external adjudication.

---

## D. Prior art that must be cited or the work is dismissed

| Work | Why it matters here |
|---|---|
| `TacticTrace` | Already does success-side trajectory capture, better than a reimplementation would |
| `SOUNDNESS.md` | Names B1 (ISA model), A2/D3 (no C-level link), B3 (no speculation), the reassembly gap, and the unchecked stack-discipline property |
| CAPRI / VerusWeave / TopoVerus / APRIL / Baldur | Proof repair is measured; "no published number" is false |
| QuickSpec, HR, CVC, AProS | Lemma discovery is a field |
| Necula, PCC | Proof-carrying code already binds certificates to binaries |
| arXiv 2608.26183 | Refusal-site mutation testing, and the self-measurement warning |
| SemantEq (Oct 2026) | A valid proof can establish the wrong statement; audits transformations, not fidelity to intent |
| Islaris, LNSym, arm-tv | ISA-model trust and translation validation |
| Candle, cake_lpr, bv_decide, Jazzline | Verified kernels/checkers and certified algebra |
| Aeneas, RefinedRust, Corten | Rust verification stack |
| CVE-2026-72844 advisory + PoC | The definitional bug class and a reproducible positive control |

---

## E. What I could not verify

- The `2,633`-line figure. It does not match the current tree under any counting rule I
  tried; it may refer to an older commit, a specific architecture, or a subset. **Unverified.
  Do not cite until pinned.**
- Per-category leaderboard numbers (client-side rendering; no `results.json` on `master`).
- That the leaderboard is empty in the strong sense. I infer it from zero issues, zero
  forks, no results file, and a submission-by-issue process. Inference, not observation.
- Candle's exact supported fragment of the HOL Light libraries s2n-bignum uses. I assess
  whole-corpus dual checking as infeasible now, but I did not measure it.
- The claim that Metamath Zero checks `set.mm` in <200 ms, and hol2dk's ~4 min. Taken from
  the brief; not independently measured.
- Any 2026 paper's internal numbers beyond its abstract, unless quoted above.

---

## 2026-12-15 literature sweep (XCII.658)

Bounded read-only sweep (access date 2026-12-15; arXiv API and official GitHub raw
README/SOUNDNESS/metadata only; no heavy compute). Full verified table, fetched
evidence, design consequences, and limitations are in
`research/receipts/xcii658-literature-sweep.md`. Sources below are grouped by the
four requested axes; every URL was fetched in this sweep.

### (a) Executable checker refinement / verified certificate checkers

- **`cake_lpr` / `cake_lsr`** (`tanyongkiam/cake_lpr` repo,
  https://github.com/tanyongkiam/cake_lpr). Fetched README: repo is "LPR proof
  checking with CakeML"; `cake_lsr` implements LSR proof checking with CakeML and
  its toolchains, and CakeML "manages its own memory in a formally verified way";
  README notes the final `cake_lpr` release on 1 Nov 2026 and continued
  `cake_lsr` development. Verified LRAT/LPR/LSR checking in CakeML is prior art.
- **LeanSAT / `bv_decide`** (`leanprover/leansat` repo,
  https://github.com/leanprover/leansat). Fetched README: package merged into Lean
  4 core as `Std.Tactic.BVDecide`; provides "a verified LRAT certificate checker"
  and `bv_decide` "verifies the generated LRAT UNSAT proof" from a SAT solver
  (e.g. CaDiCaL). Verified LRAT-backed bitvector checking in Lean is prior art.
- **TinyLRAT** — Guy Katz, *Succinct Certificates for Boolean Unsatisfiability:
  Tiny LRAT Proofs using STARKs*, arXiv:2612.12743v1 (2026-12-08),
  https://arxiv.org/abs/2612.12743. Fetched arXiv API record: title/author/date;
  abstract turns an LRAT proof into a succinct STARK certificate and compares
  checking time with `cake_lpr`. Recent proof-certificate direction, not a
  Tekmerion novelty claim.

### (b) Machine-code arithmetic proof compilation / certificates

- **s2n-bignum** (`awslabs/s2n-bignum` repo,
  https://github.com/awslabs/s2n-bignum; `SOUNDNESS.md` at
  https://github.com/awslabs/s2n-bignum/blob/main/SOUNDNESS.md). Fetched README:
  routines are pure machine code and "each function is accompanied by a
  machine-checked formal proof in HOL-Light" based on a formal machine model;
  fetched `SOUNDNESS.md`: the byte sequence proved is checked against the actual
  object file, and the document maps the remaining assumptions/gaps. Machine-code
  arithmetic proof in HOL Light is prior art.
- **Fiat-Crypto** (`mit-plv/fiat-crypto` repo,
  https://github.com/mit-plv/fiat-crypto). Fetched README title: *Fiat-Crypto:
  Synthesizing Correct-by-Construction Code for Cryptographic Primitives*;
  requires Coq/Rocq and synthesizes correct-by-construction cryptographic
  arithmetic code. Prior art for verified arithmetic-code synthesis.
- **Jasmin** — Santiago Arranz-Olmos, Gilles Barthe, Lionel Blatter, Benjamin
  Grégoire, Vincent Laporte, Paolo Torrini, *KEM-IND-CCA-Preserving Compilation
  of Jasmin's ML-KEM*, arXiv:2511.11292v2 (2025-11-14),
  https://arxiv.org/abs/2511.11292. Fetched arXiv API title/authors/date; abstract:
  preservation proof for the Jasmin compiler fully mechanized in Rocq with
  interaction-tree semantics and a relational Hoare logic. Prior art for verified
  crypto compilation.
- **Alethe** — Hans-Jörg Schurr, Mathias Fleury, Haniel Barbosa, Pascal Fontaine,
  *Alethe: Towards a Generic SMT Proof Format (extended abstract)*,
  arXiv:2107.02354v1 (2021-07-06), https://arxiv.org/abs/2107.02354. Fetched
  arXiv API title/authors/date; abstract reviews the veriT proof format and a
  generic SMT proof format for multiple solvers. Prior art for proof-certificate
  interchange.
- Standard mathematics (Farkas/nullspace linear certificates, minimal
  unsatisfiable subsets/abduction/premise selection) is not claimed as novel and
  no new mathematical claim is made here.

### (c) Schedule-independent semantics / equivalence

- **Alive2** (`AliveToolkit/alive2` repo, https://github.com/AliveToolkit/alive2).
  Fetched README: libraries for Alive2 IR, symbolic executor, LLVM→Alive2 IR
  converter, refinement check/optimization verifier, translation-validation
  tools; links the PLDI 2021 paper. Prior art for refinement/translation
  validation.
- **Souper** — Raimondas Sasnauskas, Yang Chen, Peter Collingbourne, Jeroen
  Ketema, Gratian Lup, Jubi Taneja, John Regehr, *Souper: A Synthesizing
  Superoptimizer*, arXiv:1711.04422v2 (2017-11-13),
  https://arxiv.org/abs/1711.04422. Fetched arXiv API title/authors/date; abstract
  describes a synthesizing superoptimizer for LLVM IR (and Microsoft VC++ IR).
  Prior art for SMT-guided synthesis/rewrite discovery.
- **egg** — Max Willsey, Chandrakana Nandi, Yisu Remy Wang, Oliver Flatt, Zachary
  Tatlock, Pavel Panchekha, *egg: Fast and Extensible Equality Saturation*,
  arXiv:2004.03082v3 (2020-04-07), https://arxiv.org/abs/2004.03082. Fetched
  arXiv API title/authors/date; abstract describes e-graphs and equality
  saturation for rewrite-driven compiler optimization/synthesis. Prior art for
  equality saturation/e-graph extraction.
- **Lean e-graphs** — Marcus Rossel, Andrés Goens, *Bridging Syntax and Semantics
  of Lean Expressions in E-Graphs*, arXiv:2405.10188v1 (2024-05-16),
  https://arxiv.org/abs/2405.10188. Fetched arXiv API title/authors/date; abstract
  implements equality saturation for equational reasoning in Lean, discusses
  bound variables/definitional equality, and relies on Lean's kernel for
  soundness. Prior art for Lean-side equality saturation/canonicalisation.

### (d) Preregistered/sealed evaluation / contamination-aware benchmarks

- **LeanDojo** — Kaiyu Yang, Aidan M. Swope, Alex Gu, Rahul Chalamala, Peiyang
  Song, Shixing Yu, Saad Godil, Ryan Prenger, Anima Anandkumar, *LeanDojo:
  Theorem Proving with Retrieval-Augmented Language Models*, arXiv:2306.15626v2
  (2023-06-27), https://arxiv.org/abs/2306.15626. Fetched arXiv API
  title/authors/date; abstract: open-source Lean benchmark of 98,734 theorems with
  a split requiring generalization to novel premises. Prior art for
  contamination-aware theorem-prover benchmarks/splits.
- **Registered Reports in Software Engineering** — Neil A. Ernst, Maria Teresa
  Baldassarre, arXiv:2302.03649v1 (2023-02-07),
  https://arxiv.org/abs/2302.03649. Fetched arXiv API title/authors/date;
  abstract: protocol-first review before results, introduced at MSR 2020 and now
  established in SE venues. Prior art for preregistration.
- **NeurIPS 2019 reproducibility program** — Joelle Pineau, Philippe
  Vincent-Lamarre, Koustuv Sinha, Vincent Larivière, Alina Beygelzimer, Florence
  d'Alché-Buc, Emily Fox, Hugo Larochelle, *Improving Reproducibility in Machine
  Learning Research (A Report from the NeurIPS 2019 Reproducibility Program)*,
  arXiv:2003.12206v4 (2020-03-27), https://arxiv.org/abs/2003.12206. Fetched
  arXiv API title/authors/date; abstract includes the Machine Learning
  Reproducibility checklist in the program. Prior art for reproducibility
  checklists/held-out evaluation governance.
- **OpenTimestamps Client** (`opentimestamps/opentimestamps-client` repo,
  https://github.com/opentimestamps/opentimestamps-client). Fetched README:
  command-line tool to create and validate timestamp proofs with OpenTimestamps
  using Bitcoin as a timestamp notary; also timestamps PGP-signed Git commits and
  files. Prior art for timestamp/precommitment infrastructure.

**Honest comparison.** None of the above is a Tekmerion novelty. Verified LRAT
checking (cake_lpr/LeanSAT), machine-code arithmetic proof and crypto compilation
(s2n-bignum/HOL Light, Fiat-Crypto, Jasmin), SMT proof formats (Alethe),
translation validation/superoptimization/equality saturation (Alive2, Souper, egg,
Lean e-graphs), and preregistration/reproducibility/contamination-aware split and
timestamp practice (Registered Reports, NeurIPS checklist, LeanDojo,
OpenTimestamps) are prior art. Tekmerion's claimed differentiation is the
integration/evidence lifecycle/compiler context, with no new math claim and no
frontier-superiority claim. Sources mentioned in the axis brief but not fetched
this sweep (IsaSAT/GRAT, Vale, STOKE, LFSC, publisher pages) are intentionally
omitted rather than cited from memory.

---

## 2026-12-16 — frontier sweep after 0.5.5 (XCII.675)

This section extends the 2026-12-15 note above; it does not delete or alter any
prior entry. Fifteen **new** primary sources were fetched and verified on
2026-12-16 (arXiv API/abs pages, Crossref DOI metadata, official GitHub
API/READMEs, official USENIX/Springer/HAL/DeepMind pages). Full URLs, authors,
dates, fetched evidence, access failures, omitted items, design consequences
and limits are in `research/receipts/xcii675-literature-sweep.md`. Sources
already recorded in XCII.658 remain prior art and are not duplicated here. No
new mathematical claim is made and no frontier-superiority claim is made.

### (a) Proof-producing schedule normalisation / semantics-preserving reordering / translation validation

- **Tristan & Leroy, POPL 2008** — *Formal verification of translation
  validators: A case study on instruction scheduling optimizations*,
  DOI 10.1145/1328438.1328444,
  https://doi.org/10.1145/1328438.1328444 (HAL full text:
  https://inria.hal.science/inria-00289540v1). Two translation validators with
  Coq proofs of correctness for **list scheduling** and **trace scheduling**;
  a posteriori validation inside a verified-compiler context. Prior art for
  proof-producing/verified scheduling validation.
- **Alive2, PLDI 2021** — Nuno P. Lopes, Juneyoung Lee, Chung-Kil Hur,
  Zhengyang Liu, John Regehr, *Alive2: bounded translation validation for
  LLVM*, DOI 10.1145/3453483.3454030,
  https://doi.org/10.1145/3453483.3454030; repo
  https://github.com/AliveToolkit/alive2. Bounded SMT-based translation
  validation / refinement checking for LLVM IR transformations (repo provides
  `alive-tv`, refinement check, TV plugins).
- **Trivet, arXiv:2609.19583v1 (2026-09-17)** — Chunhao Liao, Hongxu Xu,
  Xintong Zhou, Yizhou Zhang, Chengnian Sun, *LLVM Translation Validation
  Automated with Large Language Models and Lean*,
  https://arxiv.org/abs/2609.19583. Combines LLMs and Lean for automated LLVM
  translation validation; generates proof scaffolds, discharges deterministic
  obligations, delegates transformation-specific obligations to LLMs, and
  produces refinement proofs or counterexample-based refutations with successful
  verdicts checked by the Lean kernel.
- **R2C2, arXiv:2611.18036v1 (2026-11-13)** — Eunsu Kim, Sukyoung Ryu,
  Jaemin Hong, *C-to-Rust Translation Validation at the LLVM IR Level via
  AI-Assisted Refinement Proof*, https://arxiv.org/abs/2611.18036. Proves in
  Rocq that a Rust program refines a C program at LLVM IR through a chain of
  refinement relations and a common data-representation abstraction; AI-assisted
  proof construction checked by Rocq.

**Takeaway (a).** Translation validation, Coq/Lean/Rocq-checked refinement
proofs, and verified scheduling validators are established prior art. Tekmerion's
`normalise_schedule` (XCII.644) and decoded order-role / state-canonicalisation
(`cmadd_order_roles`, `xcii670-madd-schedule-order.md`) are **proof construction
for a named routine/object slice**, not general translation validation; no
semantics-preserving-reordering or general TV novelty is claimed.

### (b) Executable checker refinement and certificate checking

- **Carcara, TACAS 2023** — Bruno Andreotti, Hanna Lachnitt, Haniel Barbosa,
  *Carcara: An Efficient Proof Checker and Elaborator for SMT Proofs in the
  Alethe Format*, DOI 10.1007/978-3-031-30823-9_19,
  https://doi.org/10.1007/978-3-031-30823-9_19; repo
  https://github.com/ufmg-smite/carcara. Rust proof checker and elaborator for
  Alethe SMT proofs; can compile to WebAssembly (repo README). Executable
  checker/elaborator prior art (no soundness proof for the Rust implementation
  verified here).
- **DRAT-trim, arXiv:1610.06229v1 (2016-10-19)** — Marijn J. H. Heule, *The DRAT
  format and DRAT-trim checker*, https://arxiv.org/abs/1610.06229. Primary
  description of the DRAT clausal proof format and the DRAT-trim checker.
- **Zero-Trust Formal Methods, arXiv:2611.28704v1 (2026-11-21)** — Tobias
  Philipp, *Zero-Trust Formal Methods: AI Agents Build Verified Checkers for
  Untrusted Solvers*, https://arxiv.org/abs/2611.28704. Trusts neither agents
  nor solvers by default; solver answers count only when a verified checker
  accepts a certificate; agents generate Isabelle/HOL specifications, soundness
  proofs and reference checkers, then Verus-verified Rust checkers, with frozen
  specifications and a trust manifest. (Its reported defects in checkers/solvers
  are the authors' claims, not re-verified here.)
- **Keel, arXiv:2611.11117v1 (2026-11-08)** — Yalu Cai, Tung-Che Chang, Santosh
  Nagarakatte, *Keel: A Verified In-Kernel Proof Checker for Proof Carrying BPF*,
  https://arxiv.org/abs/2611.11117. Pure-functional checker in Lean with
  soundness against bit-vector semantics, an EmbC implementation proved to refine
  the specification without UB or leaks, and linear time/memory bounds. Strong
  prior art for executable checker refinement.

**Takeaway (b).** Verified checkers, certificate formats/elaborators, grammar
inclusion and checker refinement (including Lean-to-C/Rust formulations) are
prior art. Tekmerion's Rust↔Lean refinement remains conditional on A1–A11 with
G3 / ALE.09 open (XCII.627, XCII.651); it is an engineering/refinement obligation,
not a novel checker concept.

### (c) Machine-code arithmetic verification and proof compilation

- **Bedrock2** (`mit-plv/bedrock2`, https://github.com/mit-plv/bedrock2).
  Verified low-level programming language and compiler targeting RISC-V, with a
  program logic and an umbrella end-to-end theorem over the bedrock2 compiler,
  RISC-V specification, and pipelined Kami processor (repo README verified
  2026-12-16). Prior art for verified low-level compilation to machine code.
- **sail-x86, arXiv:2611.40606v1 (2026-11-30)** — Rui Ueyama, Takahiro Shinagawa,
  *sail-x86: Formalizing x86-64 for Full-System Execution and Machine-Code
  Verification*, https://arxiv.org/abs/2611.40606. Executable formal x86-64
  specification in Sail covering 96% (4,043/4,218) of Intel-manual instructions
  plus paging, exceptions and virtualization; validated by LLM-assisted
  translation, review, differential testing and full-system execution. Prior
  art for machine-code ISA semantics and machine-code verification.
- **Vale, USENIX Security 2017** — Barry Bond, Chris Hawblitzel, Manos
  Kapritsos, K. Rustan M. Leino, Jacob R. Lorch, Bryan Parno, Ashay Rane,
  Srinath Setty, Laure Thompson, *Vale: Verifying High-Performance Cryptographic
  Assembly Code*, https://www.usenix.org/conference/usenixsecurity17/technical-sessions/presentation/bond;
  repo https://github.com/project-everest/vale. Annotated assembly to AST with
  SMT-checked proofs, first-class proof-term AST, proven-correct taint analysis
  for side channels; verifies SHA-256 (x86/ARM), Poly1305 (x64), AES-CBC (x86).
  Distinguished Paper Award.
- **AlphaProof Code (primary technical report, 2026-11-10; not peer-reviewed)** —
  Swarat Chaudhuri, Andrew Ferraiuolo, Anton Kovsharov, Tej Chajed, Sam
  Schlesinger, Karn Seth, Jonathan Katz, Charles Sutton, Pushmeet Kohli (Google
  DeepMind; Google), *AlphaProof Code: Verifying Signal's Security at the
  Machine-Code Level*, https://google-deepmind.github.io/code-verification/;
  code https://github.com/google-deepmind/code-verification. Describes a
  multi-agent framework with an AArch64 formal semantics, Lean specifications,
  and proofs accepted only if Lean's kernel checks them against the approved
  specification, applied to `libsignal` at the machine-code level. Treated as a
  non-peer-reviewed primary report; its volume figures are not relied on here
  (the page fetched 2026-12-16 differs from the 2026-11-22 historical receipt).

**Takeaway (c).** Verified low-level compilation, executable ISA specifications,
verified assembly languages, and machine-code-level verification of real
cryptographic code are prior art (alongside XCII.658's s2n-bignum/HOL Light,
Fiat-Crypto, Jasmin). Tekmerion cannot claim machine-code verification or proof
compilation as novel; its target is certifying/repairing existing object-code
artifacts inside its evidence lifecycle.

### (d) Relational and constant-time verification

- **ct-verif, USENIX Security 2016** — Jose Bacelar Almeida, Manuel Barbosa,
  Gilles Barthe, François Dupressoir, Michael Emmi, *Verifying Constant-Time
  Implementations*,
  https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/almeida.
  Automated constant-time verification of real-world code, including benign
  local policy violations; prototype `ct-verif` using SMACK and Boogie on
  optimized LLVM implementations, evaluated on NaCl, OpenSSL, FourQ and others.
  (The `imdea-software/ct-verif` repo path returned 404 and was not verified.)
- **Relational Hoare Logic for Realistically Modelled Machine Code,
  arXiv:2505.14348v1 (2025-05-20)** — Denis Mazzucato, Abdalrhman Mohamed,
  Juneyoung Lee, Clark Barrett, Jim Grundy, John Harrison, Corina S. Pasareanu,
  https://arxiv.org/abs/2505.14348. Hoare-style low-level relational logic
  linking multiple execution traces within one specification; demonstrated on
  s2n-bignum for constant-time discipline and equivalence between optimized and
  verification-friendly routines; formalized in HOL Light.
- **Smooth, Integrated Proofs of Cryptographic Constant Time for Nondeterministic
  Programs and Compilers, arXiv:2504.15550v1 (2025-04-22)** — Owen Conoly, Andres
  Erbsen, Adam Chlipala, https://arxiv.org/abs/2504.15550. Omnisemantics and
  single-copy assertions specify constant-time/non-leakage for nondeterministic
  programs; proves data-leak-free execution of core cryptographic routines
  compiled from Bedrock2 C to RISC-V machine code in Coq.

**Takeaway (d).** Relational Hoare logic, product/two-run reasoning, and
constant-time non-interference verification are prior art, including at the
machine-code level for s2n-bignum and through compiler correctness. Tekmerion's
`relational_ir.rs` (XCII.626) is arithmetic-relation IR, not a relational program
logic or side-channel model; any relational/constant-time extension must be
positioned against these systems and claim no new RHL/constant-time theory.

**Overall takeaway.** All mechanisms verified in this sweep are standard
mathematics/engineering or established prior art. No new mathematical result is
claimed; Tekmerion's only plausible differentiation remains the composition of
exact residual/proof construction with its evidence lifecycle, decoded
order-role handling and admission/revocation discipline — an integration
hypothesis, with no frontier-superiority claim.

---

## 2026-12-16 — gap fill after 0.5.5 (XCII.676)

This section appends two literature-gap verifications; it does not alter any
prior entry and adds no new mathematical, empirical, or frontier-superiority
claim. Full URLs, fetched evidence, access failures, conflicts and limits are in
`research/receipts/xcii676-literature-gaps.md`.

### (a) s2n-bignum-bench baselines and v1.1 results (verified 2026-12-16)

- **Primary records.** arXiv:2603.14628v2 (Balaji Rao, John Harrison, Soonho
  Kong, Juneyoung Lee, Carlo Lipizzi; submitted 2026-03-15, revised 2026-04-19;
  workshop paper at AIPV 2026), https://arxiv.org/abs/2603.14628; NeurIPS 2026
  poster 139651 (authors shown on the page: Balaji Rao, Soonho Kong, Juneyoung
  Lee, Carlo Lipizzi; session 2026-12-09),
  https://neurips.cc/virtual/2026/poster/139651; leaderboard repo
  https://github.com/kings-crown/s2n-bignum-leaderboard (fetched 2026-12-16).
  The poster page is a conference artefact, not a peer-reviewed proceedings
  statement.
- **Baseline result (0/864).** The NeurIPS poster abstract states: "None of
  the original baselines solves any of the 864 functional-correctness tasks."
  The leaderboard's legacy-2,301 inline rows corroborate 0 solved on
  `functional_correctness_arm` (0/439) and `functional_correctness_x86` (0/425)
  for all six legacy entries. This 0/864 statement is poster-abstract-only; the
  fetched arXiv v2 PDF does not contain it.
- **Version counts and relation to the pinned 898-task corpus.** The leaderboard
  README table gives legacy (2,301) FC = 439 ARM + 425 x86 = **864**, and
  current v1.1 (2,622) FC = 463 ARM + 435 x86 = **898**. A local read-only count
  of `.bench/problems.json` gives 2,622 total with the same categories and FC
  = 898. Tekmerion's pinned 898-task corpus is therefore the **v1.1/current
  functional-correctness subset**, not the legacy 864 subset. The arXiv v2
  paper reports a third snapshot: 2,284 total, FC 859 (437 ARM + 422 x86),
  GPT-5.3-Codex 101/2,284 (4.4%, medium) and 121/2,284 (5.3%, high), with 0 OK
  on both FC categories. Do not mix 2,284/2,301/2,622 or 859/864/898.
- **Newer v1.1 results.** The poster abstract reports the first five
  functional-correctness successes on v1.1 (2,622 tasks), by Grok 4.6, all
  among the smallest tasks. The public leaderboard inline data fetched
  2026-12-16 has only three current-version entries, all at 0 FC (0/898), and
  no Grok 4.6 entry; `results.json` referenced by the README is absent from the
  default branch (raw fetch HTTP 404). Record the poster's five-success line as
  poster-abstract-only and not corroborated by the leaderboard data fetched.
- **What this means for Tekmerion.** These are external baselines on
  s2n-bignum-bench revisions; no comparison or superiority claim is made here.
  Any Tekmerion comparison must carry the exact revision, total and FC
  denominator, and whether the figure comes from the poster abstract, the arXiv
  paper, or leaderboard data.

### (b) Anthropic + Theorem October 2026 RISC-V assembly verification (verified 2026-12-16)

- **Primary source.** Anthropic Frontier Red Team with Theorem, *LLMs are
  making formal software verification feasible at a much larger scale*,
  published 2026-10-22 (metadata modified 2026-11-20),
  https://www.anthropic.com/research/formal-verification. First-party
  institutional announcement, **not peer-reviewed**; an italic footnote-style
  line lists 16 names (recorded in the receipt). Linked public artifacts:
  https://github.com/theorem-labs/oss-verify-proofs (repo created 2026-10-22;
  release 2026.12.2, 2026-12-13; fetch-date commit `a0df729`) and
  https://github.com/theorem-labs/rocq-linux-process-semantics (fetched
  2026-12-16).
- **Verified campaign claim.** The post states that Claude patched bugs and
  proved "there are no crashes on any input (up to 64 MB) for 239 entry points
  across 123 different OSS-Fuzz libraries", on compiled RISC-V binaries, with
  about 180 million lines of Rocq, a typical proof about 600,000 lines, and
  binaries with median length 18,000 RISC-V instructions; the proofs use
  Theorem's RISC-V instruction and Linux process semantics (LPS).
- **Stated gaps (primary post and linked docs).**
  - *Specification validity:* "'Formally verified' does not mean 'bug-free'"; a
    proof checker cannot tell whether the spec matches reality; ASan does not
    detect all memory-safety bugs, not all entry points of each library were
    verified, whole libraries and callers are not covered. The 239-entry-point
    campaign proves ASan-inclusive crash-freedom under a single-threaded,
    static, fixed-memory RISC-V/Linux model. A separate reported experiment
    proves the Linux kernel zlib implementation implements RFC 1950 on the
    x86-compiled binary (functional correctness), so "no functional
    correctness" is not a characterization of the whole programme; constant
    time is not addressed.
  - *Trusted base:* RISC-V and Linux-process formal models, exact theorem
    statements and the Rocq checker (post also notes trusting hardware, OS and
    the OCaml compiler). The artifact docs list Rocq 9.2.0, allowed axioms, LPS
    at a pinned commit, ELF-to-image tools, `oft check`'s wrapper/assumption
    audit, and state the compiler, build and binary-to-source relation are not
    in the trusted base; LPS `SCOPE.md` says the model is "best effort, not
    complete" and lists assumptions and open soundness gaps.
  - *x86/ARM coverage:* proofs are about single-threaded static RISC-V binaries
    linked against musl, not the x86 or ARM builds most users run, nor glibc
    dynamic linking; the x86 zlib experiment used Claude-generated, heavily
    tested x86 semantics whose perfection the authors say they cannot be sure
    of. The proof repo states proofs are about static riscv64 binaries built
    with clang 20.1.8 against musl, not source and not x86-64 builds.
  - *Provenance / release:* a subset of proofs is published; proofs that may
    reveal unpatched bugs are withheld; some proofs were adapted from Anthropic
    proofs under Apache-2.0/MIT; build records carry upstream commit, recipe,
    compiler, flags, binary SHA-256s and are rebuilt by a release gate; the
    announcement acknowledges a bug-patching loop and reward-hacking controls.
- **Artifact count difference.** At fetch (2026-12-16) the public repo README
  and `index/PROOFS.md` report **104 entry points in 34 libraries** with proofs
  and **20,759 statements (795 proved, 58 known false, 9 suspected false, 478
  blocked by the model, 19,419 open; 306 halts statements)**. This differs from
  the October campaign's 239/123; the counts have different scopes and dates,
  and no reconciliation is claimed.
- **What Tekmerion is and is not.** Tekmerion is not novel in
  machine-code-level formal verification, binary-level proof, proof-checker
  checking, provenance/hash pinning, or trusted-base enumeration; these are
  established prior art. Anthropic/Theorem is a different target and pipeline
  (OSS-Fuzz entry points, RISC-V/LPS/Linux model, campaign-scale automated
  proof generation and bug patching), while Tekmerion targets exact
  residual-driven certificate construction/repair for named s2n-bignum
  object-code slices inside its evidence lifecycle. No frontier-superiority
  claim is made.
