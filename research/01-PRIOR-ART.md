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
