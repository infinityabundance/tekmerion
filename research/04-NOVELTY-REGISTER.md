# 04 — Novelty register

**Date:** 2026-11-22. Companion to `05-FRONTIER-FACTS.md`; evidence in `research/receipts/`.

## How to read this

Taxonomy is exactly: `EXISTING` · `KNOWN_COMBINATION` · `UNVERIFIED_COMBINATION` ·
`PLAUSIBLY_NOVEL` · `DEMONSTRATED_ADVANCE`.

Novelty increases left to right. Nothing here is `DEMONSTRATED_ADVANCE`: that requires a result,
and this register records designs. `EXISTING` means the mechanism as stated is published;
`KNOWN_COMBINATION` means the combination is published; `UNVERIFIED_COMBINATION` means the
constituents exist and I could not verify that anyone composed them; `PLAUSIBLY_NOVEL` means I
searched and found nothing close, which is not the same as nothing existing.

### Evidence markers (applied in every row)

- **[P]** quotation or measurement from a primary source, recorded in a receipt.
- **[S]** a dedicated search was run and logged (`receipts/n-mechanism-search-log.md`).
- **[†]** **no dedicated search was run.** The nearest neighbour is named from the repository,
  the prior-art audit, or general knowledge. Treat the classification as provisional.
- **[2°]** the neighbour is cited from secondary coverage and was not fetched here.

### The discipline I applied

If a constituent technique exists, the row cannot exceed `UNVERIFIED_COMBINATION`. I therefore
downgraded two rows that the earlier audit (`01-PRIOR-ART.md`) had marked more favourably: M-B
and M-F, whose *constituents* are known but whose stated compositions are not published.

---

## Table A — v2 mechanisms

| Mechanism | Nearest neighbour(s) with citation | What remains unclaimed | Class | The single experiment that would settle it |
|---|---|---|---|---|
| **M-A** De-optimisation / proof by twin: prove a simple twin, discharge twin ≡ shipped with `ensures2`, compose | **Published in-tree.** s2n-bignum `doc/program_equivalence.md` §2: prove `unopt` functional correctness, prove `unopt ↔ interm1 ↔ final` by `ensures2`, compose by transitivity, derive `ensures` on the optimised core — for `bignum_montmul`/`montsqr` p256/p384/p521 **[P]**. Foundation: Mazzucato et al., relational Hoare logic `L2`, arXiv 2505.14348 **[P]** | Only the **agent policy**: an agent choosing to *invent* a de-optimised twin as a proof move, and the measured FC solve-rate delta at equal budget. The scalar reference already exists in-tree (`arm/*/unopt/*.o`), so "the twin" is not the new part | **EXISTING** | Two-arm A/B on the same 40 FC tasks at fixed token and kernel-call budget: arm T may introduce a twin, arm C may not. Endpoint: kernel-accepted `ensures` proofs of the **shipped** object. Pre-register both arms and the identical attempt count |
| **M-B** External certified algebra (Gröbner / ideal-membership cofactors, in-kernel ring check, LRAT for bit-width side conditions) into HOL Light **object-code** proofs | `bv_decide` in Lean; Jazzline inside Jasmin; Cadical/LRAT in HOL Light; HOL Light's own integer ring/ideal machinery **[2°]**; AlphaProof Code already proves bit-vector side conditions "in Lean's kernel" **[P]** | Certified algebra *beneath* s2n-bignum's `ensures` goals at object-code scale: emitting cofactors and LRAT so that the hand-written bit-vector block shrinks, with the same theorem accepted | **UNVERIFIED_COMBINATION** | Replace the hand-written bit-vector side-condition block in one `bignum_montmul_p256` proof with an emitted certificate. Endpoint: the same theorem accepted by the pinned kernel, with fewer proof-script lines and reported checker time. Reject if the certificate checker must be trusted |
| **M-C** Executable ISA model as a cheap falsifier: run each proposed invariant on the machine model before the kernel | s2n-bignum CI co-simulation (`SOUNDNESS.md` B1); LNSym, Islaris, arm-tv **[2°]**. AlphaProof Code: "Agents also try to falsify a goal before work on it starts, to avoid wasting resources on unprovable subgoals" **[P]** | The *role* in the loop and the two metrics: kernel calls per accepted proof, and false invariants reaching the kernel. Falsify-before-prove is already practice; per-invariant model execution with those metrics is not published | **UNVERIFIED_COMBINATION** | Instrument the loop so every candidate invariant is executed on the model first. Endpoint: ratio of kernel invocations to kernel-accepted proofs, gate on vs off, plus the count of invariants the model refutes that the ungated loop would have sent to the kernel |
| **M-D** Cross-ISA proof transport from the system's own proved lemmas; cache holds no human proof text | Per-architecture proof developments: s2n-bignum has both `arm/proofs/bignum_montmul_p256.ml` and `x86/proofs/bignum_montmul_p256.ml`, each stating its own `*_SUBROUTINE_CORRECT` about its own object; they share libraries (`common/bignum.ml`) but **not proof terms** (measured: 0 files in either proofs tree load a shared spec module). Proof-term transport across equivalences: PUMPKIN Pi, arXiv 2010.00774 **[P]**. Query "cross-ISA" returned 8 hits, all binary translation or build repair **[S]** | Transporting *proof terms* (not specifications) between ISAs, through a machine-checked relation between the two ISA models. No near neighbour found, but no dedicated query on "cross-architecture proof reuse" was run **[†]** | **UNVERIFIED_COMBINATION** | Ablate the cache: measure conditional x86 solve rate given ARM-proved lemmas versus unconditional, at equal budget, with cache order ablated. Reject if the transport requires the x86 proof text |
| **M-E** DSFB on symbolic-simulation traces: per-step term size, abbreviation count, open side conditions; typed early-cutoff reason instead of timeout | Branch-and-bound / early cutoff in ATP; learned search guidance; timeout prediction **[2°]**. AlphaProof Code's falsify-before-work gate **[P]**. Negative control: one-step transition ranking is "insufficient as a long-horizon search value", 282.3 vs 308 of 987 solved, arXiv 2609.32908 **[P]** | The typed residual vector (term size, abbreviation count, open side conditions) as an *early cutoff with a reason*, never a timeout label. The only nearby thing is an untyped falsification gate | **UNVERIFIED_COMBINATION** | On recorded symbolic-simulation traces, compare accepted proofs per kernel call for: no cutoff, timeout-only cutoff, DSFB typed cutoff. Endpoint is kernel-accepted proofs per kernel call; no timeout may be used as a training label |
| **M-F** `rustc` output verified against **s2n-bignum's own specification**; no new ISA model; held-out by construction | **AlphaProof Code**: stock `rustc` 1.98.1 → AArch64, verified at machine level, "the Rust compiler is _not_ trusted", arXiv site 2026-11-10 **[P]**. Aeneas / RefinedRust / hax / Corten: source-level, trust `rustc` **[2°]**. Translation validation: seL4, arm-tv **[2°]** | The pairing, not the headline: **HOL Light**, **s2n-bignum's existing `ensures` spec**, a pinned object digest, and a contamination-free held-out set. "Nobody has verified `rustc` output at machine level" is now false | **UNVERIFIED_COMBINATION** | Compile one openssl-rs P-256 kernel with a pinned `rustc`, record the object's SHA-256, prove s2n-bignum's `ensures` statement about it in HOL Light. Endpoint: kernel-accepted or not, with version and digest in the claim. Then repeat on a held-out sibling |

---

## Table B — N1–N12

| Mechanism | Nearest neighbour(s) with citation | What remains unclaimed | Class | The single experiment that would settle it |
|---|---|---|---|---|
| **N1** Partial proof term with typed holes as the search state; residual = hole count, hole type complexity, unification-failure pair | Typed holes as a first-class synthesis context: Hazelnut Live, arXiv 1805.00155; LLMs prompted on a hole's typing context, arXiv 2409.00921 (OOPSLA 2024) **[S]**. Goal-count heuristics in Aesop/`auto`; proof-graph goal selection in CoCo-Prover, arXiv 2610.09681 **[P]** | The three-part residual and the equal-budget comparison against goal-size pruning. **Blocking feasibility issue:** HOL Light has no dependent typed holes or evars — it is an LCF goalstack. N1 needs Lean/Coq/Agda, or a bespoke elaborator | **UNVERIFIED_COMBINATION** | In a term-level prover, log the triple at every step; fit a ranker; endpoint = nodes expanded to first kernel-accepted proof at equal kernel-call budget versus a goal-count-only baseline |
| **N2** CEGIS for lemmas: SMT counterexample → generalised lemma → kernel proof; count only lemmas reused in another proof | CEGIS / invariant synthesis (SyGuS, Sketch lineage); theory exploration (QuickSpec, HipSpec, AProS) **[2°]**; LemmaNet, arXiv 2603.22114 (ASE 2026), discovers and adapts helper lemmas from program comprehension **[P]** | The **reuse-in-a-different-proof** metric as the only countable yield, and generalisation of the counterexample rather than of the source code | **UNVERIFIED_COMBINATION** | On 20 failing obligations, run the counterexample → lemma → kernel loop. Endpoint: number of kernel-checked lemmas that are used in a *different* proof, with the reuse witnessed by a dependency check |
| **N3** Conformal prediction / distribution-free abstention for doomed branches; preregistered coverage, fail closed | Conformal prediction: Angelopoulos & Bates, arXiv 2107.07511 **[P]**. Learnable conformal abstention for LLMs/VLMs, arXiv 2502.06884 **[P]**. Queries "conformal prediction theorem proving" (15 hits, none relevant), "… proof search" (0), "… code generation abstention" (1, LLM abstention only) **[S]** | Applying conformal coverage to *proof-search abstention*: an unclaimed combination. Risk to state explicitly: the guarantee needs exchangeability, which a temporal hold-out (S2) may violate; and the "label" is a kernel timeout, not a clean ground truth | **PLAUSIBLY_NOVEL** (not demonstrated) | Preregister 90% coverage of "doomed" labels on a calibration split. Endpoint: empirical coverage and false-abstention rate on a temporal hold-out. Fail closed if coverage is below the bound minus slack |
| **N4** Dense kernel-grounded reward `r_t = -ΔGoalComplexity - λ·KernelCalls + μ·CertificateProgress`; sparse vs dense at equal budget | Verifier-in-the-loop per-step feedback, arXiv 2503.09730; step-aware Lean verification as reward, arXiv 2506.04592; hybrid predicted+real reward on GPU, arXiv 2610.21881; RLPAF and intrinsic MCTS reward, arXiv 2408.08152; outcome reward from the Lean compiler, arXiv 2504.06122 **[S]** | The exact residual and the **kernel-call** budget as the comparison axis. "Dense beats sparse" is not the claim to make — it is already studied and mixed | **EXISTING** (mechanism) | Sparse vs dense at equal kernel-call *and* token budget on the same task set. Endpoint: kernel-accepted proofs. Include a negative control (constant reward, same compute). Pre-register the exact reward formula |
| **N5** Proof repair by transporting proof terms along a semantics-preserving diff; zero-search transport, statement guarded | PUMPKIN Pi, arXiv 2010.00774: "transport across equivalences", zero search, "does not rely on axioms beyond those Coq assumes" **[P]**. s2n-bignum `ensures2` composition **[P]**. CAPRI / VerusWeave / TopoVerus for contract-aware repair **[2°]** | Transport along a **code** diff whose equivalence is a machine-checked object-code theorem, plus a **guard that the theorem statement is unchanged**. PUMPKIN Pi changes types, so statements change by construction | **UNVERIFIED_COMBINATION** | For K kernels whose optimisation is covered by a proved `ensures2`, measure the fraction of old proof terms that transport with **zero search** and pass a statement-identity check. Endpoint: zero-search transport rate with zero statement changes |
| **N6** Dual-logic acceptance with a translation certificate; planted bugs (binder capture, definition shadowing, implicit-argument mismatch) must be caught | Lean `comparator` + AlphaProof Code gatekeeper: "the statement **and every definition it depends on**", held-out copy, standard axioms only **[P]**. hol2dk → Dedukti; OpenTheory; ProofCert framework **[2°]** | A certificate for the **translation itself**, with the three planted bug classes as controls. Statement-identity checking is a different, weaker check | **UNVERIFIED_COMBINATION** | Plant one bug from each class into the HOL Light → Lean translator. Endpoint: detection at zero false alarms over a corpus of N correctly translated theorems |
| **N7** Slice ISA equivalence over instructions the shipped kernel actually executes; bind to the slice digest; mutation controls must fire | s2n-bignum CI co-simulation (`SOUNDNESS.md` B1) and per-instruction coverage accounting; LNSym/Islaris **[2°]** | Slice extraction from *actual traces*, digest binding so a model change revokes proofs, and mutation controls that are required to fire. The prior audit found no object-byte digest checks in `tools/` or the Makefiles (prior audit, `01-PRIOR-ART.md`; not re-measured here) | **UNVERIFIED_COMBINATION** | Extract the executed-instruction slice for one kernel. Endpoint: the slice digest changes when one executed instruction's semantics is mutated, **and** the proof fails under that mutation. If the control does not fire, the claim is dead |
| **N8** Relational leakage by transformation: prove the transformer once; a leaky control must be distinguished or the build fails | Jasmin (speculative CT at source + one compiler pass); s2n-bignum sequential-only CT (`SOUNDNESS.md` B3 excludes speculation) **[2°]** | Proving the transformation once and making the **negative control** a build gate, rather than a paper observation | **UNVERIFIED_COMBINATION** | Implement a leaky variant (data-dependent branch) and a non-leaky twin. Endpoint: the check rejects the leaky one and accepts the non-leaky one, both reported. A check that passes both is not a check |
| **N9** Cross-logic failure intersection (HOL Light vs Lean) as a diagnosis channel feeding N2 | Differential testing; cross-prover lemma reuse; proof mining **[2°]**. No dedicated search run **[†]** | Using the *intersection of failing subgoals* as a precision-weighted diagnosis signal, and measuring whether the lemmas it yields unblock the original proof | **UNVERIFIED_COMBINATION** | Take N obligations that fail in both logics. Endpoint: fraction of intersected subgoals whose synthesised lemma (N2) unblocks the original proof; report the base rate from non-intersected subgoals |
| **N10** Proof difficulty as a specification-health metric; detect a weakened postcondition (e.g. Montgomery `out < m` dropped) | Mutation testing of specifications: AlphaProof Code's 17 synthetic mutants, 16 with specification-level refutations **[P]**. NACT, arXiv 2503.01538 **[2°]**. Weakened assurance theorem found by audit, arXiv 2608.18822 **[2°]** | Difficulty *collapse* as the signal, combined with mutation sensitivity, rather than either alone. Requires a difficulty metric that is stable under irrelevant edits | **UNVERIFIED_COMBINATION** | Delete `out < m` from the Montgomery postcondition. Endpoint: the difficulty metric collapses **and** a mutation control fires; restore and require both to reverse. Calibrate first that the metric does not move on semantics-preserving edits |
| **N11** GPU-parallel certificate checking with CPU aggregation and recheck; target 2× replay at identical accepted theorems | CPU-parallel proof checking: Isabelle/PIDE multi-core checking, arXiv 1207.3441 **[P]**. Verified sequential checkers: `cake_lpr`, `Par` **[2°]**. GPU *prediction* of Lean verdicts (4.2× throughput on one H100) is a surrogate, not a checker, arXiv 2610.21881 **[P]**. Queries "GPU proof checking parallel" (4 hits, none relevant), "parallel proof checking Coq" (2, neither a checker) **[S]** | GPU certificate checking itself: nothing found. **Structural ceiling:** LCF derivations are sequentially dependent, so the parallel unit is *independent obligations*, not a single derivation. A 2× target must be stated per-obligation, not per-derivation | **UNVERIFIED_COMBINATION** | Check M independent obligations with GPU workers, CPU aggregation and a full recheck. Endpoint: wall-clock speedup at an **identical set of accepted theorems** (not identical proofs). Report the independence fraction — it is the hard upper bound on any speedup |
| **N12** SemantEq-preserving transforms as a contamination probe; original-minus-transform gap is the memorisation score | CodeMorph, arXiv 2506.17627: "26 semantic-preserving transformation methods", −24.67% accuracy **[P]**. Dynamic Benchmarking, arXiv 2503.06643: "dynamic benchmarks can resist against the data contamination problem" **[P]**. RustMizan, arXiv 2607.04729: "semantics-preserving code mutants for contamination testing" **[P]**. Haroon et al., arXiv 2504.04372: SPMs cause failure in 78% of previously localised faults **[P]** | Only the instantiations: admissibility decided by **SemantEq on Lean statements**, applied to a **proof-search** benchmark, with kernel-accepted completion as endpoint. The mechanism is occupied four times over | **EXISTING** (mechanism) | On the pinned FC task set, generate SemantEq-admissible transforms. Endpoint: solve-rate drop for a model whose training cut-off precedes the tasks, versus a temporal hold-out. The difference is the memorisation score; report it with a confidence interval |

---

## Feasibility warnings (read before dispatching)

1. **N1 presupposes an elaborator.** HOL Light's kernel gives you `thm` values from tactics; it
   does not expose a partial proof term with typed holes. N1 on HOL Light requires either a
   substrate change (Lean/Coq) or building an elaborator — a project, not a task. This is the
   single largest unstated dependency in the N-list.
2. **N11 is bounded by independence, not by hardware.** In an LCF kernel each inference depends
   on earlier ones. GPU parallelism buys throughput across *independent obligations*; it does
   not accelerate one derivation. State the target as "2× per-obligation throughput over a task
   batch", not "2× replay".
3. **N3's guarantee needs exchangeability.** A temporal hold-out is not an exchangeable sample.
   The conformal bound holds on the calibration distribution; on a shifted test distribution it
   does not, which is exactly why the "fail closed if calibration degrades" clause is part of
   the mechanism and not an extra.
4. **N10 needs a difficulty metric that is invariant to irrelevant edits.** Without that control,
   "difficulty collapse" will fire on every refactor and the signal is worthless. The control is
   part of the experiment, not an appendix.

## What this register does not claim

- It does not claim N1–N12 are new. Fourteen of eighteen rows are `UNVERIFIED_COMBINATION`,
  which is a statement about the literature I could search, not about the world.
- It does not claim any of these works. No row is `DEMONSTRATED_ADVANCE`, and none can become so
  without a kernel-accepted result at a pinned version.
- Where a row rests on secondary coverage, it is marked `[2°]`; where no dedicated search was
  run, it is marked `[†]`. Those rows are the first to re-check before any external claim.

---

## Table C — XXV extraction (2026-11-27)

Evidence: `research/receipts/xxv-literature.md` and `research/receipts/xxv-search-log.md`.
This table is deliberately more conservative than the review that prompted it. Classifications
follow the discipline above; `PLAUSIBLY_NOVEL` is used only where the logged search found nothing
close, and is marked weak where the search was narrow.

### Correction of record

- **"Replay a certificate through the LCF kernel" is `EXISTING`.** Harrison's SOS work builds
  Positivstellensatz/ideal-cofactor certificates externally and replays them in HOL Light; the
  kernel checks each step. The mechanism is not new and must never be claimed as such. What may be
  unclaimed is the *application* to instruction-derived machine-code arithmetic (§ probe 1).
- **de Bruijn factor is not proof amplification.** It is text-bytes ÷ text-bytes; it has no
  certificate-operation denominator. Do not conflate them.

| Mechanism | Nearest neighbour(s), with evidence | What remains unclaimed | Class | The single experiment that settles it |
|---|---|---|---|---|
| **W1** Derive canonical-residue witnesses `q`, `r` (`x − r = q·p`, `0 ≤ r < p`) from the instruction-derived equations and replay them in HOL Light | CoqCryptoLine hand-writes the assembly model and supplies carry/flag hints, then checks CAS-produced ideal cofactors in Coq **[P]**; Fiat computes the Montgomery quotient as a compile-time constant of a hand-written algorithm **[P]**; Harrison SOS replays cofactor certificates in HOL Light **[P]** | Deriving `q`/`r` **from the lifted machine-code equations** (not from a human model) and closing the canonical-residue obligation by kernel replay | **UNVERIFIED_COMBINATION** | The negation prototype (`XXV.C` step 3): produce `q = [a>0]`, `r = q·p − a` from the instruction equations; `equals_thm`; human proof text not read |
| **W2** Premise selection by a certificate's own coefficient support (`λᵢ ≠ 0`) inside an LCF proof search | Sparse linear-combination/Farkas practice; CoqCryptoLine's "elimination of ideal generators through variable substitution" **[P]**; no support-driven selection inside an LCF search found | Selecting the *antecedents* of a kernel arithmetic close from the certificate's non-zero coefficients, so unneeded normalisations never happen | **UNVERIFIED_COMBINATION** | Instrument the close's premise set; ablate `λᵢ ≠ 0` selection vs the current set; endpoint is the close phase in absolute inferences |
| **W3** Proof amplification `A = I_expanded / N_certificate_operations` | de Bruijn factor (different units) **[P]**; proof-compression work reports nodes/bytes, not certificate ops; `all:"proof amplification"` = 357 term-colliding hits | A reported ratio whose denominator is certificate steps, beside the expanded-inference count | **PLAUSIBLY_NOVEL (weak)** | Only after a certificate backend exists; report `A` with `I_expanded`, `N_ops`, checking time and bytes together |
| **W4** Silent-acceptance mutation of a verified checker's refusal sites | PIT `TRUE_RETURNS`/`RETURN_VALS` operators **[P]**; Carcara ships `tests/regression/invalid` with the rule "cases in `invalid/` must be rejected. No case may panic." **[P]** | Applying the *operator* (refusal → plausible `Ok`) to a verified checker's refusal sites and reporting an **assertion-strength** score separate from reachability | **UNVERIFIED_COMBINATION** | `XXV.E`: run operator 2 on `guard.rs`/`freeze.rs`/`lib.rs`/`wire.rs`; a mutant survives unless a test asserts the refusal; report two scores |
| **W5** Column-wise polynomial reduction (AMulet) over machine-instruction partial products, replayed in an LCF kernel | AMulet2 column-wise over circuits/C source with Coq/Frama-C **[P]**; Fiat associational→columns in Coq **[P]**; CryptOpt asm + Coq equivalence **[P]** | The three-way composition over *machine-code* partial products with kernel replay | **UNVERIFIED_COMBINATION** | A multiplication prototype (`XXIII.F4`): recover `c_k + Σ_{i+j=k} aᵢbⱼ = r_k + B·c_{k+1}` from the instructions; replay in HOL Light |

### Negative results worth keeping

- **No prior art found** that derives modular witnesses from an implementation's arithmetic
  structure (Q1), recognises the conditional-subtract/conditional-add idiom automatically (Q6), or
  reports primitive inference counts for machine-code verification other than Fox ITP 2015 (Q7).
  Each is "not found after query X", not "does not exist"; the search log names the queries.
- **No published inference-count comparison** of `INT_ARITH_TAC` vs a hand-built linear combination
  in HOL Light exists (Q8). The Isabelle reflection ratio (1–2 orders) is the only nearby number.

---

## Table D — Residual-directed inverse telescoping: prior art position (2026-12-06, T11.40.12.1–.3)

This section positions the programme's claim — **adaptive, residual-directed synthesis of
low-cost certified mathematical decompositions** — against the literature. It adds no claim of
mathematical novelty. The telescoping/antidifference machinery, difference algebra, invariant
generation by recurrence solving, productive failure, interpolation and proof-cost minimisation
are all prior art; the only candidate contribution is how an **exact residual** is extracted,
aligned and exploited to drive representation expansion, temporal inference and certified cost
optimisation. The 6 December review is the source for every entry marked unverified; entries 6
and 8 were independently verified by the orchestrator and are treated as given.

### D.1 Entries

- **Gosper, R. W. (1978). Decision procedure for indefinite hypergeometric summation.** PNAS 75(1): 40–42, 1978. verified: no (as cited in the 6 December review; title attributed from the standard citation, not re-checked).
  relation: a decision procedure that, for a hypergeometric term `f`, finds `g` with `g(k+1) − g(k) = f(k)` or proves none exists — i.e. indefinite hypergeometric antidifference. overlap with this work: this is exactly the residual-correction equation `D_T G = r` restricted to hypergeometric sequences; any claim that “find `G` with `D_T G = r`” is new is false. difference: our residual `r` is derived from a concrete machine-state transition and may involve multi-variable monomials, memory-index ghosts and non-hypergeometric terms; Gosper's algorithm is not used and no generalisation of it is claimed.
- **Karr, M. (1981). Summation in finite terms.** Journal of the ACM 28(2): 305–350, 1981; and **Schneider, C. (2005). Productive Use of Difference Fields / difference rings** (parameterised telescoping and symbolic extensions). verified: no (as cited in the 6 December review; Karr venue/pages and the Schneider reference are stated from standard citation and were not re-checked).
  relation: difference fields and difference rings provide the algebraic setting for telescoping (`D_T G = r`), parameterised telescoping, and adjunction of symbolic extensions so an antidifference can be expressed. overlap with this work: our representation expansion — adding a ghost `W` and degree-2 monomial keys — is an instance of adjoining structure until the difference equation is solvable; the algebra is established. difference: we choose the extension adaptively in response to a concrete residual from a transition system, require a kernel-checked certificate, and score the decomposition's cost; no new algebra or decision procedure is claimed.
- **Bundy, A. (1991). The Use of Proof Plans to Sum Series.** In Automated Deduction — CADE-9 (or the corresponding 1991 report), 1991. verified: no (as cited in the 6 December review; venue/pages not re-checked).
  relation: proof plans and **difference matching** (rippling) route a proof by the syntactic differences between a goal and its skeleton, including summation of series. overlap with this work: difference structure is used to direct search, and residual alignment is morally a difference-matching idea. difference: our trigger is an exact algebraic residual with a defined correction equation (`D_T G = r`), solved and certified, rather than a rewrite plan over a proof state; the alignment is numeric/symbolic over monomials, not term rewriting.
- **Ireland, A., & Bundy, A. (1996). Productive Use of Failure in Inductive Proof.** Journal of Automated Reasoning 16(1–2): 79–111, 1996. verified: no (as cited in the 6 December review; volume/pages not re-checked).
  relation: a failed proof is analysed productively — rippling failure suggests a missing lemma or generalisation, which is conjectured and proved. overlap with this work: failure/residual is treated as information that triggers new structure (a lemma or a representation extension), not as a dead end. difference: our failure signal is an exact residual `r ≠ 0` with a well-posed correction target, not a blocked proof state; the resulting correction must be kernel-certified and is subject to a cost objective.
- **Craig, W. (1957). Three uses of the Herbrand–Gentzen theorem in relating model theory and proof theory.** Journal of Symbolic Logic 22(3): 269–285, 1957 (standard reference for Craig interpolation). verified: no (as cited in the 6 December review; citation stated precisely from the standard reference but not re-checked).
  relation: Craig interpolation yields an intermediate assertion `I` over the shared vocabulary with `A ⊢ I` and `I ⊢ B`, and is a standard route to discovering intermediate assertions/invariants. overlap with this work: both discover an intermediate object that bridges a gap. difference: interpolation returns an assertion over a shared signature; we synthesise a correction **term** solving an exact difference equation and optimise its certified cost. No claim that interpolation, or interpolation-based invariant discovery, is new.
- **Humenberger, M., Jaroschek, M., & Kovács, L. (2017). Automated Generation of Non-Linear Loop Invariants Utilizing Hypergeometric Sequences.** ISSAC 2017, DOI 10.1145/3087604.3087623, arXiv:1705.02863. verified: yes (DOI 10.1145/3087604.3087623; arXiv:1705.02863).
  relation: generates non-linear loop invariants by solving recurrences and using hypergeometric/Pólya-style templates, including exponential closed forms. overlap with this work: the `W`-ghost / `2 EXP (64*k)` structure and recurrence-solving route to an invariant are directly anticipated; the invariant shape is not new. difference: they synthesise invariants for loops from recurrence systems, whereas we take an exact residual from a machine-code-lifted transition and adaptively expand the representation (ghost, monomial keys) to cancel it, with a kernel certificate and a cost model. The overlap is substantial and must be stated, not minimised.
- **CryptoLine (2017). Algebraic certificates for machine arithmetic** (title and author list as cited in the 6 December review; the review's ePrint id could not be confirmed). verified: no (as cited in the 6 December review; ePrint id unverified, title/authors not independently confirmed).
  relation: produces algebraic (ideal/cofactor) certificates for machine-arithmetic routines and replays them in Coq, with a hand-written assembly model and supplied carry/flag hints. overlap with this work: certifying machine arithmetic by algebraic certificates, replayed in a proof assistant, is established prior art. difference: CryptoLine starts from a human model and hints; we derive the residual from lifted machine-code equations and synthesise the correction/invariant. The certificate-checking mechanism is not new.
- **Flatt, O., Coward, S., Willsey, M., Tatlock, Z., & Panchekha, P. (2022). Small Proofs from Congruence Closure.** arXiv:2209.03398. verified: yes (arXiv:2209.03398).
  relation: produces small congruence-closure proofs and explicitly accounts for the **cost of the derivation**, not merely its textual length. overlap with this work: certified cost optimisation of a derivation/decomposition is prior art, and “small” must be defined by an operation-cost model, not by bytes. difference: they minimise congruence-closure derivations; we compare representation choices for a residual-cancelling decomposition under our own cost model. No comparative result against their method is claimed.

### D.2 Novelty position (explicit and conservative)

**Prior art (not claimed as novel).** Telescoping and antidifferences (Gosper; Karr/Schneider); difference
fields and rings; invariant generation by recurrence solving (Humenberger–Jaroschek–Kovács); productive
failure and lemma discovery (Bundy; Ireland–Bundy); interpolant-based intermediate-assertion discovery
(Craig); algebraic certificates for machine arithmetic (CryptoLine); and proof-cost minimisation
(Flatt et al.). The `W`-ghost and the exponential/monomial invariant shape are anticipated by the
hypergeometric-invariant work; the certificate-replay mechanism is anticipated by CryptoLine and by
Harrison's SOS replay.

**Contribution hypothesis (not established).** The candidate contribution is *adaptive,
residual-directed synthesis of low-cost certified mathematical decompositions*, specifically:
(a) **adaptive representation expansion triggered by exact residual structure** — the engine adds a
g host or monomial key because the residual's support demands it, not from a fixed template;
(b) **temporal inference over residual trajectories** — residuals across transition steps are treated
as a trajectory that constrains the next representation choice; and (c) **certified cost optimisation
of decompositions** — among corrections that solve `D_T G = r`, the engine selects by a declared
operation-cost model. Each of these is a hypothesis about a mechanism; none has been shown to beat
any prior method.

**Not established.** No advantage over any of the above methods is established. No controlled,
matched-budget comparison has been run for most of them; the only cost evidence is in-sample and
same-engine (three ARM Curve25519 routines, including one loss). The `madd` result is not blind
discovery (see §D.3 and `research/16-DSFB-FRONTIER-2026-12.md`). Where this register says
“difference”, it means a structural distinction, not a measured improvement.

### D.3 Contamination note carried with the claim

The discovered `W*C` on `madd` coincides with Harrison's hand-written expression at
`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`
(`2 EXP (64 * k) * (2 EXP 64 * val(read X7 s) + val(read X6 s))`). The `madd` case therefore
validates the **mechanism** on a target whose answer was already in the trusted corpus; it is **not**
blind-discovery evidence for the contribution hypothesis. Any novelty claim that rests on `madd`
must carry this note.

---

## Table E — Coarsening and refinement prior art (2026-12-06, XCII.195, T11.41.10)

This table positions the integration claimed by T11.41 — **exact, temporally
informed residual-signature coarsening** — against the abstraction-refinement and
equality-saturation literature. Every entry carries an explicit `verified:` field.
`verified: no` means the source is named from general knowledge or a secondary
survey and was **not** fetched or checked in this cycle; it is not a claim that
the source is wrong, only that it was not verified here. `verified: yes` names the
DOI/arXiv record that was checked.

- **Algebraic multigrid (AMG) / adaptive smoothed aggregation — coarse correction
  and selective refinement.** Classical AMG builds a coarse-grid correction and
  refines adaptively where the coarse correction is insufficient. verified: no
  (named from general knowledge; no precise reference fetched in this cycle).
  relation: a coarse correction selected by measuring a fine residual, and
  selective refinement where the coarse signal fails. overlap with this work: the
  coarse/detail split and “refine only where the coarse correction is
  insufficient” are established. difference: AMG targets linear systems and does
  not carry an exact, kernel-checked residual identity or a theorem-proving cost
  model.
- **Giacobazzi, Ranzato, Scozzari, *Making Abstract Interpretations Complete*,
  Journal of the ACM, 2000** — abstraction completeness and refinement.
  verified: no (citation as supplied in the brief; not fetched/checked this
  cycle). relation: completeness of an abstract interpretation is repaired by
  refining the abstract domain; a coarse domain can be too coarse to prove a
  property. overlap with this work: the coarse projection can lose a distinction,
  so refinement is required. difference: abstract-interpretation completeness is
  about domain refinement for a property, not an exact residual equation solved
  and certified; the coarse-zero-with-detail disqualification here is an exact
  algebraic identity, not a Galois-connection completeness condition.
- **CEGAR — counterexample-guided abstraction refinement.** verified: no (standard
  technique; not fetched this cycle). relation: an abstract model is refined when a
  spurious counterexample is found. overlap with this work: refinement is
  triggered by a discrepancy between the abstraction and the concrete object.
  difference: CEGAR refines a model against a counterexample trace; here the trigger
  is an exact residual `r ≠ 0` from a lifted machine transition, and the response is
  a certified correction term, not a model refinement.
- **Predicate abstraction with adjustable-block encoding (Beyer, Keremoglu)** —
  granularity affects verification cost. verified: no (citation as given in the
  brief; not fetched/checked this cycle). relation: the block encoding — the
  granularity of the abstraction — changes the cost of verification. overlap with
  this work: the experiment of this cycle measures atoms/providers/monomials at
  two granularities (flat vs grouped). difference: ABE is a SAT encoding choice for
  predicate abstraction; the measured quantities here are exact residual monomials
  and the correction the solver returns, and no claim is made that the granularity
  ordering transfers.
- **Willsey, Nandi, Wang, Flatt, Tatlock, Panchekha (2021), “egg: Fast and Extensible
  Equality Saturation”, POPL 2021, DOI 10.1145/3434304, arXiv:2004.03082.**
  verified: yes. relation: equality saturation with e-graphs and an extensible
  rewrite/analysis interface; cost- and extraction-aware. overlap with this work:
  representation choice and extraction under a cost model are prior art, and a
  rewrite system is a legitimate way to expand a representation. difference: egg
  saturates equalities over a term language with rewrites; the present work derives
  an exact residual from a transition, expands the *algebraic* representation
  (ghost weight, monomial degree) in response to that residual, and requires a
  kernel-checked certificate. No comparative result against egg is claimed.

**Caveat — multigrid does not transfer automatically.** AMG convergence is a
statement about a linear operator and its coarse-grid correction; it says nothing
about the validity of a coarse residual for a theorem prover, where the coarse
projection must lift exactly (`lift(coarse) + detail = original`) and the
correction must be certified. A coarse grid that converges numerically can still
drop the residual that matters (`CoarseZeroWithDetail`). The connection between
multigrid convergence and residual-signature coarsening in theorem proving needs
its own formal analysis and is not claimed here.

**Scope of the novelty claim.** Novelty is claimed only for the **integration** —
*exact, temporally informed residual-signature coarsening* — not for its
components. Coarse correction and adaptive refinement (AMG), abstraction
completeness and refinement (Giacobazzi–Ranzato–Scozzari), counterexample-guided
refinement (CEGAR), granularity-aware encodings (ABE), and cost-aware extraction
after equality saturation (egg) are all prior art. The components are not new; only
the claimed composition is, and it is not established to beat any prior method.

---

## 2026-12-15 novelty boundary note (XCII.658)

This note adds a boundary clarification only; it does not delete or alter the
existing entries above and adds no new mathematical claim.

- **Standard mathematics and established mechanisms are prior art.** Linear
  certificates / Farkas' lemma / nullspace duality (including rational witnesses
  of the form `A v = 0`, `e^T v != 0`), minimal unsatisfiable subsets (MUS),
  abduction, and premise selection are standard mathematics/algorithms. LRAT/LPR
  proof checking and verified checkers are prior art (e.g. `cake_lpr`/`cake_lsr`
  and LeanSAT/`bv_decide` documented in
  `research/receipts/xcii658-literature-sweep.md`), as are equality
  saturation/e-graphs (egg and Lean e-graph work),
  SMT-guided synthesis (Souper), translation validation/refinement checking
  (Alive2), verified machine-code arithmetic and crypto synthesis/compilation
  (s2n-bignum/HOL Light, Fiat-Crypto, Jasmin), generic SMT proof formats (Alethe),
  and preregistration / reproducibility checklists / contamination-aware
  theorem-prover splits / timestamping (Registered Reports in SE, NeurIPS
  reproducibility program, LeanDojo, OpenTimestamps). None is claimed as novel.
- **Terminology alignment.** The obstruction-witness and required-relationship
  machinery in `research/receipts/xcii630-obstruction-witness.md` and
  `research/receipts/xcii648-required-relationships.md` should be described using
  standard linear-certificate and MUS/abduction terminology. Its inclusion-
  minimality check is standard MUS-style minimization, not a new mathematical
  result.
- **Tekmerion's claimed differentiation is integration / evidence lifecycle /
  compiler context.** That means exact residual-driven certificate discovery and
  repair inside the machine-code compiler/evidence pipeline, digest binding and
  revocation/admission semantics, mutation/held-out controls, and sealed-reserve
  evaluation discipline (see the local receipts named above and
  `xcii655-cmadd-heldout-mutations.md`, `xcii627-rust-refinement.md`,
  `xcii641-reserve-run.md`). This is a composition/integration hypothesis, not a
  new theorem about Farkas/nullspace duality, MUS, LRAT, equality saturation, or
  preregistration.
- **No frontier-superiority claim.** No fetched source is claimed to be
  outperformed; comparisons are structural/positional only. Full verified source
  table, evidence lines, design consequences, and limitations are in
  `research/receipts/xcii658-literature-sweep.md`.

---

## 2026-12-16 — capability-to-prior-art mapping after 0.5.5 (XCII.675)

This section adds a positional mapping only; it does not delete or alter existing
entries and adds no new mathematical or empirical claim. Fifteen new primary
sources were fetched and verified on 2026-12-16; full URLs, authors, dates,
evidence and limits are in `research/receipts/xcii675-literature-sweep.md`.
**Mathematical facts and standard techniques are not novel. No frontier-
superiority claim is made.** Existing XCII.658 prior art remains in force.

| Verified capability | Prior art verified this sweep (and in XCII.658) | What remains distinctive vs standard |
|---|---|---|
| Proof-producing schedule normalisation / semantics-preserving instruction reordering / translation validation | Tristan & Leroy POPL 2008 (Coq-verified translation validators for list and trace scheduling); Alive2 PLDI 2021 (bounded SMT LLVM translation validation); Trivet arXiv:2609.19583 (LLM+Lean checkable LLVM TV); R2C2 arXiv:2611.18036 (Rocq refinement proof at LLVM IR); existing XCII.658: Souper, egg, Lean e-graphs, Alive2 repo | **Standard:** translation validation, verified scheduling validators, refinement proofs, SMT/e-graph rewriting. **Distinctive only if integration holds:** Tekmerion's `normalise_schedule` (XCII.644) emits typed obligations/discharged-swap witnesses and decoded order-role/state canonicalisation (`cmadd_order_roles`, XCII.670) constructs proofs for a **named routine/object slice** inside its evidence lifecycle. This is not general translation validation and claims no new schedule-equivalence theory. |
| Executable checker refinement and certificate checking | Carcara TACAS 2023 (Alethe checker/elaborator in Rust); DRAT-trim arXiv:1610.06229; Zero-Trust Formal Methods arXiv:2611.28704 (Isabelle/HOL soundness + Verus-verified Rust checkers for untrusted solvers); Keel arXiv:2611.11117 (Lean checker soundness + EmbC refinement + complexity bounds); existing XCII.658: `cake_lpr`/`cake_lsr`, LeanSAT/`bv_decide`, TinyLRAT, Alethe | **Standard:** proof formats, elaborators, verified checkers, grammar inclusion, and executable refinement to target languages. Tekmerion's Rust↔Lean refinement remains conditional on **A1–A11** with **G3 / ALE.09 open** (`xcii627-rust-refinement.md`, `xcii651-rust-checker-alignment.md`); this is an open refinement obligation, not a novel checker concept. Distinctive only as digest-bound checker identity/revocation integration and canonical interchange discipline, not as verified checking itself. |
| Machine-code arithmetic verification and proof compilation | Bedrock2 repo (verified low-level compiler targeting RISC-V and end-to-end processor theorem); sail-x86 arXiv:2611.40606 (Sail executable x86-64 semantics and machine-code verification); Vale USENIX Security 2017 (verified assembly via SMT, side-channel taint analysis); AlphaProof Code 2026-11-10 primary technical report (AArch64 machine-code Lean proofs of libsignal; **not peer-reviewed**); existing XCII.658: s2n-bignum/HOL Light, Fiat-Crypto, Jasmin | **Standard:** verified low-level compilation, formal ISA specifications, verified assembly languages, machine-code arithmetic proof, and machine-level verification of real cryptographic code. Tekmerion cannot claim these as novel. Distinctive only as certifying/repairing **existing object-code artifacts** and managing frozen-engine digests, admission/revocation and held-out evaluation; no verified-compiler or new ISA-model claim. |
| Relational and constant-time verification | ct-verif USENIX Security 2016 (automated constant-time verification of LLVM implementations via SMACK/Boogie); Relational Hoare Logic for Realistically Modelled Machine Code arXiv:2505.14348 (HOL Light, s2n-bignum constant-time and optimized/verification-friendly equivalence); Smooth Integrated Proofs arXiv:2504.15550 (omnisemantics constant-time from Bedrock2 C to RISC-V, Coq) | **Standard:** relational Hoare logic, product/two-run reasoning, constant-time non-interference, machine-code relational verification, and compiler preservation proofs. Tekmerion's `relational_ir.rs` (XCII.626) is arithmetic-relation IR, not a relational program logic or side-channel model; no relational/constant-time kernel-checked Tekmerion result exists yet (T11.108.6 open). Any extension must compare against these and claims no new RHL/constant-time theory. |

**Standard mathematics and established mechanisms are prior art.** Translation
validation, proof-producing scheduling validation, DRAT/LRAT/Alethe proof
checking and elaboration, verified checkers and executable refinement, Sail ISA
specifications, verified assembly languages, omnisemantics, relational Hoare
logic, product-program verification and constant-time non-interference are all
prior art. None is claimed as novel, and no new mathematical fact is asserted.

**Scope of any novelty claim.** As in the 2026-11-22 register and the 2026-12-15
XCII.658 note, novelty is claimed at most for the **integration** of exact
residual-driven proof construction, decoded order-role/state canonicalisation,
checker identity/digest binding and admission/revocation semantics, frozen-engine
and held-out/sealed-reserve discipline inside the machine-code evidence
lifecycle. This remains a composition hypothesis, is not established to beat any
prior system, and carries no frontier-superiority claim.

---

## 2026-12-16 — gap fill after 0.5.5 (XCII.676)

This section records two gap-fill sources and their boundary; it does not alter
existing entries and adds no mathematical or frontier-superiority claim. Full
URLs, access evidence, conflicts and limits are in
`research/receipts/xcii676-literature-gaps.md`.

| Capability / claim area | Verified prior art (2026-12-16) | Boundary for Tekmerion |
|---|---|---|
| External benchmark baselines on s2n-bignum-bench | NeurIPS 2026 poster 139651 (conference poster abstract, not proceedings): 0/864 functional-correctness for all original baselines on the legacy 2,301-task revision; v1.1 (2,622; FC = 463 ARM + 435 x86 = 898) first five FC successes (Grok 4.6, all smallest tasks), poster-only. Leaderboard README: legacy 2,301 FC 439+425=864; current 2,622 FC 463+435=898; inline rows corroborate 0/864 legacy and show 0/898 for three current entries, with no Grok entry; `results.json` absent (HTTP 404). arXiv:2603.14628v2 (AIPV 2026 workshop): 2,284 total, FC 859 (437+422), GPT-5.3-Codex 4.4%/5.3%. | Tekmerion's pinned 898-task corpus is the **v1.1/current** FC subset, not legacy 864 (local `.bench/problems.json`: 2,622 total, FC 898). No comparison or superiority claim; any comparison must state revision, denominator, and source type. The poster-only Grok/v1.1 line is not leaderboard-corroborated here. |
| Machine-code-level verification at scale (RISC-V/assembly, Rocq) | Anthropic Frontier Red Team with Theorem (2026-10-22, first-party announcement, not peer-reviewed; https://www.anthropic.com/research/formal-verification): 239 entry points across 123 OSS-Fuzz libraries, no crashes for any input <64 MB on compiled RISC-V binaries, ~180M lines Rocq, ~600k lines/typical proof, median 18k-instruction binary; LPS + Rocq. Public artifact `theorem-labs/oss-verify-proofs` (2026-12-16) reports 104 entry points in 34 libraries proved, 20,759 statements (795 proved). | Established prior art for machine-code verification, automated proof generation at scale, proof-checker checking, and bug-finding/patching pipelines. Tekmerion cannot claim these as novel. Anthropic/Theorem scope differs (OSS-Fuzz entry points under RV64GC/LPS/Linux, crash-freedom campaign; separate x86 zlib RFC 1950 functional proof); Tekmerion targets residual-driven proof construction/repair for named s2n-bignum object-code slices in its evidence lifecycle. No frontier-superiority claim. |
| Trusted base / provenance / semantic-model limits | Anthropic/Theorem stated gaps: specification validity ("formally verified does not mean bug-free"; ASan incomplete; not all entry points; callers excluded), trusted base (Rocq kernel/axioms, RISC-V/Linux models/LPS, ELF-image tools, `oft check`, statement text; hardware/OS/OCaml also), x86/ARM+glibc coverage gap, provenance via build records + SHA-256 + release gate + weekly recheck, LPS SCOPE assumptions/soundness gaps, release subset/withholding and reward-hacking controls. | Trusted-base enumeration, binary SHA-256 pinning, build/provenance records, model-version pinning, and checker-identity discipline are prior art. Tekmerion's frozen-engine digests/admission/revocation should be claimed only as integration inside its evidence lifecycle, not as novel provenance/checker practice. Specification-relative correctness and model assumptions must be stated honestly; no absolute bug-freedom claim. |
| Constant-time / functional-correctness framing | Anthropic/Theorem post does not address constant time (absence, not exclusion) and reports a separate x86 zlib functional-correctness experiment; fuzz specs can encode functional laws. | Do not attribute "no functional correctness" or "no constant time" to Anthropic/Theorem; the 239-entry-point campaign is crash-freedom under the stated model. Tekmerion's relational/constant-time work remains compared against XCII.675 sources (ct-verif, relational Hoare logic, etc.), not against this post. |

**No new mathematical claim, no frontier-superiority claim.** Sources are
external prior art/reference baselines; Tekmerion's only candidate distinction
remains the integration hypothesis in XCII.658/XCII.675 and the existing
register entries above.
