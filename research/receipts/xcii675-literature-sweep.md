# XCII.675 — frontier literature sweep after 0.5.5 (verified primary sources)

- **Date / access date:** 2026-12-16 (all fetches below occurred on 2026-12-16, UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `f9436e38936ed62fb2145a0de654eab1a8efe114` (`f9436e3`), working tree clean at start and at receipt time. No commit, push, tag, or branch switch was performed.
- **Task context:** T11.108.2-adjacent literature check for 0.5.5 positioning. No production source change was made.
- **Method / tools:** read-only `curl` HTTPS fetches against the arXiv API (`export.arxiv.org/api/query`) and `arxiv.org/abs` pages, the Crossref REST API (`api.crossref.org`), the official GitHub REST API and raw READMEs, and official project/venue pages (USENIX, Springer, HAL, Google DeepMind). `pdftotext` was used on the fetched HAL and Vale PDFs only to read their title/abstract text. No network writes, no builds, no proof runs, no external compute.
- **Existing material consulted (not modified):** `research/receipts/xcii658-literature-sweep.md`; the tail of `research/01-PRIOR-ART.md`; `research/04-NOVELTY-REGISTER.md`; local context receipts `xcii626-relational-ir.md`, `xcii627-rust-refinement.md`, `xcii644-schedule-normalisation.md`, `xcii651-rust-checker-alignment.md`, `xcii663-cmadd-order-sensitivity.md`, `xcii669-madd-schedule-verification.md`, `xcii670-madd-schedule-order.md`, `xcii672-madd-fresh-seed.md`, `xcii674-release-0.5.5.md`; and the open T11.108 items in `TODO.md` (read only; `TODO.md` was not edited).
- **Scope:** 15 **new** verified primary sources beyond the 15 already recorded in XCII.658, across the four requested areas. Sources already verified in XCII.658 (LRAT/LPR, s2n-bignum, Fiat-Crypto, Jasmin ML-KEM, Alethe, Alive2 repo, Souper, egg, Lean e-graphs, LeanDojo, Registered Reports, NeurIPS reproducibility, OpenTimestamps, etc.) are not re-verified or duplicated here; they remain prior art.

> **No research-result / coverage / synthesis claim.** This receipt records literature verification and positioning only. It reports **no** new theorem, benchmark, coverage row, independent construction, reproduction, or frontier-superiority claim, and no claim that Tekmerion outperforms any cited system. All quoted numbers below are metadata/abstract statements of the cited sources, not Tekmerion measurements.

---

## 1. Verified sources (15 new primary records)

### (a) Proof-producing schedule normalisation / semantics-preserving reordering / translation validation

1. **Formal verification of translation validators: A case study on instruction scheduling optimizations** — Jean-Baptiste Tristan, Xavier Leroy. **POPL 2008** (35th ACM SIGPLAN-SIGACT Symposium on Principles of Programming Languages), pp. 17–27. DOI `10.1145/1328438.1328444`; HAL record `inria-00289540v1`.
   - **URLs:** https://doi.org/10.1145/1328438.1328444 ; https://inria.hal.science/inria-00289540v1 ; PDF https://inria.hal.science/inria-00289540v1/file/validation-scheduling.pdf
   - **Claim relied on:** the paper presents two translation validators with Coq proofs of correctness, for two instruction-scheduling optimizations: list scheduling and trace scheduling; translation validation validates a transformed program a posteriori and is used in a verified-compiler setting.
   - **Verification evidence:** Crossref API record fetched (title, authors, POPL venue, date 2008-01-07, DOI); HAL landing page `citation_title`/`citation_author`/`citation_conference_title` fetched (HTTP 200); HAL PDF fetched (HTTP 200, `application/pdf`) and its abstract read with `pdftotext`. The ACM DL landing page returned HTTP 403 to automated `curl`; the bibliographic record was verified via Crossref and the full text via HAL.

2. **Alive2: bounded translation validation for LLVM** — Nuno P. Lopes, Juneyoung Lee, Chung-Kil Hur, Zhengyang Liu, John Regehr. **PLDI 2021** (Proceedings of the 42nd ACM SIGPLAN International Conference on Programming Language Design and Implementation), published 2021-06-18. DOI `10.1145/3453483.3454030`.
   - **URLs:** https://doi.org/10.1145/3453483.3454030 ; project repo https://github.com/AliveToolkit/alive2 ; author-hosted PDF linked from the repo README: https://web.ist.utl.pt/nuno.lopes/pubs/alive2-pldi21.pdf
   - **Claim relied on:** bounded translation validation / refinement checking for LLVM IR transformations; the official repo describes Alive2 IR, symbolic executor, LLVM→Alive2 IR converter, refinement check, and translation-validation plugins/tools (`alive-tv`, `alivecc`).
   - **Verification evidence:** Crossref API DOI record fetched (title, authors, PLDI 2021 venue, 2021-06-18); repo `README.md` fetched (paper link present; tool/library list); linked PLDI PDF HEAD returned HTTP 200 `application/pdf`. ACM DL landing page returned HTTP 403 to automated `curl`; DOI metadata and author-hosted PDF cover the record.

3. **LLVM Translation Validation Automated with Large Language Models and Lean** — Chunhao Liao, Hongxu Xu, Xintong Zhou, Yizhou Zhang, Chengnian Sun. **arXiv:2609.19583v1**, submitted 2026-09-17.
   - **URL:** https://arxiv.org/abs/2609.19583
   - **Claim relied on:** Trivet combines LLMs and Lean for automated translation validation of LLVM transformations; it generates structured proof scaffolds, discharges deterministic obligations automatically, delegates transformation-specific obligations to LLMs, and produces refinement proofs or counterexample-based refutations with every successful verdict checked by the Lean kernel. (Abstract also states 148 LLVM transformations: 147 verified or refuted, one unresolved — cited only as the authors' own abstract result.)
   - **Verification evidence:** arXiv API metadata fetched (title, five authors, 2026-09-17, full abstract); `https://arxiv.org/abs/2609.19583` returned HTTP 200.

4. **C-to-Rust Translation Validation at the LLVM IR Level via AI-Assisted Refinement Proof** — Eunsu Kim, Sukyoung Ryu, Jaemin Hong. **arXiv:2611.18036v1**, submitted 2026-11-13.
   - **URL:** https://arxiv.org/abs/2611.18036
   - **Claim relied on:** R2C2 validates C-to-Rust translation by proving in Rocq that the Rust program refines the C program, by comparing both compiled to LLVM IR, with a common abstraction relating data representations and a chain of refinement relations; proof construction is AI-assisted and Rocq checks the proofs. (Abstract reports 486 of 519 LLM translations proved correct and three incorrect translations found — authors' own result, not reproduced here.)
   - **Verification evidence:** arXiv API metadata fetched (title, three authors, 2026-11-13, full abstract); `https://arxiv.org/abs/2611.18036` returned HTTP 200.

### (b) Executable checker refinement and certificate checking

5. **Carcara: An Efficient Proof Checker and Elaborator for SMT Proofs in the Alethe Format** — Bruno Andreotti, Hanna Lachnitt, Haniel Barbosa. **TACAS 2023** (International Conference on Tools and Algorithms for the Construction and Analysis of Systems), Lecture Notes in Computer Science, Springer. DOI `10.1007/978-3-031-30823-9_19`.
   - **URLs:** https://doi.org/10.1007/978-3-031-30823-9_19 ; repo https://github.com/ufmg-smite/carcara
   - **Claim relied on:** Carcara is a proof checker and elaborator for SMT proofs in the Alethe format (README); the Springer page description says proofs from SMT solvers ensure correctness independently of implementation and identifies Alethe as an established SMT proof format generated by veriT and cvc5. Repo README states Rust/Cargo implementation and ability to compile to WebAssembly.
   - **Verification evidence:** Crossref API DOI record fetched (title, three authors, TACAS 2023, LNCS, Springer); DOI resolved (HTTP 200) to Springer chapter page with matching `citation_title`/`citation_author`/`citation_conference_title` metadata and abstract description; GitHub API repo metadata and raw `README.md` fetched; repo URL HTTP 200. (No formal soundness theorem for the Rust implementation was verified/claimed.)

6. **The DRAT format and DRAT-trim checker** — Marijn J. H. Heule. **arXiv:1610.06229v1**, submitted 2016-10-19.
   - **URL:** https://arxiv.org/abs/1610.06229
   - **Claim relied on:** the paper describes the DRAT format for clausal proofs and the DRAT-trim proof checker.
   - **Verification evidence:** arXiv API metadata fetched (title, author, 2016-10-19, abstract); `https://arxiv.org/abs/1610.06229` returned HTTP 200.

7. **Zero-Trust Formal Methods: AI Agents Build Verified Checkers for Untrusted Solvers** — Tobias Philipp. **arXiv:2611.28704v1**, submitted 2026-11-21.
   - **URL:** https://arxiv.org/abs/2611.28704
   - **Claim relied on:** the farm trusts neither AI agents nor solvers by default; a solver answer counts only if a verified checker accepts its certificate. For each component, agents generate an Isabelle/HOL specification, soundness proof and code-generated reference checker, then a fast Rust implementation verified with Verus against a specification mirroring the Isabelle definitions; specifications are frozen after review, and a trust manifest lists what remains trusted. Abstract states it built trust chains for SAT (verified LRAT checking), SMT, answer-set programming, and Verus's final verification-condition step, and reports finding soundness defects in three proof checkers (including drat-trim) and five solvers — these are the authors' own claims, not re-verified here.
   - **Verification evidence:** arXiv API metadata fetched (title, author, 2026-11-21, full abstract); `https://arxiv.org/abs/2611.28704` returned HTTP 200.

8. **Keel: A Verified In-Kernel Proof Checker for Proof Carrying BPF** — Yalu Cai, Tung-Che Chang, Santosh Nagarakatte. **arXiv:2611.11117v1**, submitted 2026-11-08.
   - **URL:** https://arxiv.org/abs/2611.11117
   - **Claim relied on:** Keel specifies an in-kernel proof checker as a pure functional program in Lean and proves soundness against bit-vector semantics; it implements the checker in EmbC and proves the C implementation refines the functional specification without undefined behavior or memory leaks, plus linear time and memory bounds by an amortized potential argument. Abstract also reports 13 bugs found while formalizing BCF's in-kernel checker (authors' claim).
   - **Verification evidence:** arXiv API metadata fetched (title, three authors, 2026-11-08, full abstract); `https://arxiv.org/abs/2611.11117` returned HTTP 200.

### (c) Machine-code arithmetic verification and proof compilation

9. **Bedrock2** — `mit-plv/bedrock2` repository (project, no single paper title claimed here). GitHub repo created 2018-05-29, updated 2026-12-15, default branch `master`.
   - **URL:** https://github.com/mit-plv/bedrock2
   - **Claim relied on:** repository README describes a work-in-progress language and compiler for verified low-level programming, a verified compiler targeting RISC-V, a source language with a program logic, and an umbrella integrating bedrock2, a bare-metal RISC-V compiler, a RISC-V specification (`riscv-coq`), a 4-stage pipelined RISC-V processor (`kami`), processor/specification correspondence, and an end-to-end theorem about a concrete program (IoT lightbulb demo).
   - **Verification evidence:** GitHub API repo metadata fetched; raw `README.md` fetched; GitHub URL HTTP 200. Verified at repo level only; no Coq build or theorem check was run.

10. **sail-x86: Formalizing x86-64 for Full-System Execution and Machine-Code Verification** — Rui Ueyama, Takahiro Shinagawa. **arXiv:2611.40606v1**, submitted 2026-11-30.
    - **URL:** https://arxiv.org/abs/2611.40606
    - **Claim relied on:** executable formal specification of x86-64 written in Sail, covering 96% (4,043 of 4,218) of the instructions in Intel's architecture manual plus paging, exception handling and virtualization; validated by LLM-assisted translation, manual review, hardware differential testing and full-system execution; abstract also demonstrates machine-code verification by extracting straight-line blocks from handwritten assembly and checking proposed shorter rewrites with sail-x86 (authors' own statements, not reproduced here).
    - **Verification evidence:** arXiv API metadata fetched (title, two authors, 2026-11-30, full abstract); `https://arxiv.org/abs/2611.40606` returned HTTP 200.

11. **Vale: Verifying High-Performance Cryptographic Assembly Code** — Barry Bond, Chris Hawblitzel, Manos Kapritsos, K. Rustan M. Leino, Jacob R. Lorch, Bryan Parno, Ashay Rane, Srinath Setty, Laure Thompson. **26th USENIX Security Symposium (USENIX Security 17)**, 2017; USENIX page marks it a Distinguished Paper Award winner.
    - **URLs:** https://www.usenix.org/conference/usenixsecurity17/technical-sessions/presentation/bond ; repo https://github.com/project-everest/vale ; official PDF https://project-everest.github.io/assets/vale2017.pdf
    - **Claim relied on:** Vale supports automated verification of high-performance assembly code; it transforms annotated assembly into an AST while generating proofs about the AST verified via an SMT solver, and the AST is a first-class proof term that can be analyzed by proven-correct code before extraction into standard assembly. The paper abstract reports a proven-correct taint-analysis engine checking freedom from digital side channels and verification of SHA-256 on x86 and ARM, Poly1305 on x64, and AES-CBC on x86.
    - **Verification evidence:** USENIX page `citation_title`/`citation_author`/`citation_publication_date`/`citation_conference_title` metadata and abstract fetched (HTTP 200); repo GitHub API metadata and raw `README.md` fetched (README links the USENIX 2017 paper); official PDF fetched (HTTP 200 `application/pdf`) and title/abstract read with `pdftotext`.

12. **AlphaProof Code: Verifying Signal's Security at the Machine-Code Level** — Swarat Chaudhuri, Andrew Ferraiuolo, Anton Kovsharov, Tej Chajed, Sam Schlesinger, Karn Seth, Jonathan Katz, Charles Sutton, Pushmeet Kohli (Google DeepMind; Google). **Primary technical report and artifact site dated 2026-11-10**; **not peer-reviewed**.
    - **URLs:** https://google-deepmind.github.io/code-verification/ ; code repo https://github.com/google-deepmind/code-verification
    - **Claim relied on:** the report describes a multi-agent AI framework for formal software specification and verification applied to `libsignal` at the machine-code level, with a formal semantics of AArch64 machine code, Lean specifications, and proofs accepted only if Lean's kernel checks them against the approved specification; its abstract states the proofs cover Signal's post-quantum PQXDH handshake and Triple Ratchet and connect protocol-level security guarantees to the unmodified code of a widely used cryptographic protocol implementation. Treated as a primary but **non-peer-reviewed** technical report, not as a peer-reviewed fact.
    - **Verification evidence:** project page fetched (HTTP 200) and title/authors/date/abstract read; GitHub repo API metadata fetched (`full_name=google-deepmind/code-verification`, created 2026-10-26, updated 2026-12-16). Note: the existing historical receipt `research/receipts/alphaproof-code.md` (fetched 2026-11-22) quotes 6.3 million lines / ~27,000 lines; the page fetched on 2026-12-16 states in its abstract ~6.0 million lines of Lean proof code / ~28,000 lines of trusted specifications and AArch64 semantics, and in the body says the repository contains over 6.1 million lines counting comments and blank lines. The historical receipt was not edited; no volume figure is relied on in this sweep.

### (d) Relational and constant-time verification

13. **Verifying Constant-Time Implementations** — Jose Bacelar Almeida, Manuel Barbosa, Gilles Barthe, François Dupressoir, Michael Emmi. **25th USENIX Security Symposium (USENIX Security 16)**, 2016.
    - **URL:** https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/almeida
    - **Claim relied on:** the paper proposes automated verification of constant-time security of real-world code, including implementations that locally/intentionally violate the constant-time policy when the violations are benign and leak no more than public outputs; it implements the approach in the prototype `ct-verif`, leveraging SMACK and Boogie and verifying optimized LLVM implementations, and reports results on NaCl, OpenSSL, FourQ and other off-the-shelf libraries.
    - **Verification evidence:** USENIX page `citation_title`/`citation_author`/`citation_publication_date`/`citation_conference_title` metadata and abstract text fetched (HTTP 200).

14. **Relational Hoare Logic for Realistically Modelled Machine Code** — Denis Mazzucato, Abdalrhman Mohamed, Juneyoung Lee, Clark Barrett, Jim Grundy, John Harrison, Corina S. Pasareanu. **arXiv:2505.14348v1**, submitted 2025-05-20.
    - **URL:** https://arxiv.org/abs/2505.14348
    - **Claim relied on:** introduces a Hoare-style logic for low-level expressive relational verification, linking multiple execution traces within a single specification; demonstrates the approach on the s2n-bignum library, proving both constant-time discipline and equivalence between optimized and verification-friendly routines; formalized in HOL Light.
    - **Verification evidence:** arXiv API metadata fetched (title, seven authors, 2025-05-20, full abstract); `https://arxiv.org/abs/2505.14348` returned HTTP 200.

15. **Smooth, Integrated Proofs of Cryptographic Constant Time for Nondeterministic Programs and Compilers** — Owen Conoly, Andres Erbsen, Adam Chlipala. **arXiv:2504.15550v1**, submitted 2025-04-22.
    - **URL:** https://arxiv.org/abs/2504.15550
    - **Claim relied on:** formalizes a notion of constant-time / non-leakage for nondeterministic programs using omnisemantics and plain single-copy assertions, and uses the theory to prove data-leak-free execution of core cryptographic routines compiled from Bedrock2 C to RISC-V machine code, with modular program-logic and compiler-correctness theorems integrated into an end-to-end Coq theorem.
    - **Verification evidence:** arXiv API metadata fetched (title, three authors, 2025-04-22, full abstract); `https://arxiv.org/abs/2504.15550` returned HTTP 200.

---

## 2. Omitted / unverified / access-failure items

- **ACM DL direct landing pages returned HTTP 403** to automated `curl` for `10.1145/1328438.1328444` and `10.1145/3453483.3454030`. Both records were verified via Crossref API metadata and full-text PDFs (HAL for Tristan–Leroy; author-hosted PDF linked from the Alive2 repo for Alive2). No content was cited from memory.
- **`ct-verif` repository not verified.** `https://github.com/imdea-software/ct-verif` returned 404; GitHub repository search showed only an images repository and a fork, neither accepted as the official primary repo. Only the USENIX Security 2016 paper page was verified and cited.
- **AlphaProof Code is not peer-reviewed** (primary technical report/artifact site). Its volume figures differ across the historical local receipt (2026-11-22) and the page fetched on 2026-12-16; no volume figure is used in the synthesis. The GitHub code repo was verified only at metadata level; no artifact check was run.
- **Additional metadata-verified candidates fetched but not included in the 15-source synthesis (scope cap; no claim rests on them):** arXiv:2311.14246 (*Constant-Time Wasmtime, for Real This Time*, Gu & Shacham, 2023-11-24); arXiv:2402.13506 (*Towards Efficient Verification of Constant-Time Cryptographic Implementations*, Cai, Song & Chen, 2024-02-21); arXiv:2209.01129 (*Binsec/Rel*, Daniel, Bardin & Rezk, 2022-09-02); arXiv:2611.23574 (*Apply All, Prove Once: Embedding Parameterized Lemmas in DRAT*, Bryant, Battleman & Heule, 2026-11-17); arXiv:2603.14628v2 (*s2n-bignum-bench*, Rao, Harrison, Kong, Lee & Lipizzi, 2026-03-15 / v2 updated 2026-04-19). Each had arXiv API metadata and arXiv abs HTTP 200 verified.
- **Not searched/fetched this sweep; not cited:** IsaSAT/GRAT, STOKE, LFSC, SuperCOP/ctgrind, F*/Low*, EasyCrypt primary records, and a `project-everest/fstar` repo check (the probed path returned 404). Absence here means "not verified in this sweep", not "does not exist".
- **Existing XCII.658 sources** were not re-fetched or re-verified in this sweep and remain prior art as recorded there.
- **No independent benchmark/build/reproduction:** no proof build, Coq/Lean/Rocq check, Rust build, or Tekmerion comparison was run.

---

## 3. Concrete design consequences for Tekmerion

1. **Schedule-independent construction / decoded order roles.** Tristan–Leroy (Coq-verified validators for list and trace scheduling), Alive2 (bounded LLVM translation validation), Trivet (Lean-checked LLVM TV), and R2C2 (Rocq-checked LLVM IR refinement) establish verified scheduling/TV as mature prior art. Tekmerion's `normalise_schedule` (`src/tools/arith_derive/schedule.rs`, XCII.644) and decoded order-role / state-canonicalisation machinery (`cmadd_order_roles`, `xcii670-madd-schedule-order.md`) are **proof construction for a named routine/object slice**, not general translation validation. Keep claims scoped to accepted decoded order-role slices and evidenced object-bound verdicts; do not claim general semantics-preserving reordering. If a future change generalises beyond named routines, the comparison bar is Alive2/Trivet/R2C2-style validation/refinement proofs, not an e-graph or tactic heuristic.

2. **Proof-producing normalisation.** `normalise_schedule` emits typed obligations and discharged-swap witnesses for independent adjacent operations, and refuses unknown/control-flow/aliasing cases. That is an obligation-carrying normalisation mechanism, not a new proof theory. Keep the multiset/permutation and dependency-edge validation explicit, and state that the kernel-checked theorem is produced by the existing tactic/answer path for the named routine; a general "proof-producing reordering compiler" would be new work against the Tristan–Leroy / Alive2 / Trivet / R2C2 prior art, not an extension already proved here.

3. **Executable checker refinement (conditional A1–A11 / G3).** Carcara (Alethe checker/elaborator), DRAT-trim, Zero-Trust (Isabelle/HOL soundness + Verus-verified Rust checkers for untrusted solvers), and Keel (Lean soundness against bit-vector semantics + EmbC refinement without UB/leaks + complexity bounds) show that executable checker refinement, grammar inclusion and certified proof checking are standard, well-developed obligations. Tekmerion's refinement remains conditional on A1–A11 and **G3 / ALE.09 is still open** (`xcii627-rust-refinement.md`, `xcii651-rust-checker-alignment.md`). Concrete next step (consistent with T11.108.2): formalise the remaining parser/grammar-inclusion or canonical-interchange refinement, prove the Rust↔Lean implication under named assumptions, and record checker identity/digests; do not describe the checker refinement as complete.

4. **Relational / constant-time extension.** ct-verif (LLVM/Boogie relational constant-time verification), the machine-code relational Hoare logic in HOL Light applied to s2n-bignum (constant-time + optimised/verification-friendly equivalence), and omnisemantics constant-time proofs from Bedrock2 C to RISC-V machine code directly overlap any relational/constant-time extension. Tekmerion's existing `relational_ir.rs` (XCII.626: `WeightedLimbSum`, `CarryRecurrence`, `ModularCongruence`, `ProductAccumulator`, `MemoryFrameCondition`, `LoopInvariant`) is arithmetic-relation IR, not a relational program logic or a side-channel model. For T11.108.6, first define a two-run/product semantics and leak model in the same kernel-checked lifecycle, compare against the HOL Light machine-code RHL and omnisemantics approaches, and land one development-corpus instance or an exact blocker; do not claim relational Hoare logic, product-program verification, or constant-time verification as novel.

5. **Machine-code verification and proof compilation positioning.** Bedrock2, sail-x86, Vale, and AlphaProof Code (plus XCII.658's s2n-bignum/HOL Light, Fiat-Crypto, Jasmin) establish verified low-level compilation, executable ISA specifications, verified assembly languages, and machine-code-level verification of real cryptographic code as prior art. Tekmerion should continue to position its contribution as certifying/repairing existing object-code artifacts and managing the evidence lifecycle (digest binding, revocation/admission, frozen engine, held-out controls), not as a new machine-code proof calculus or verified compiler.

6. **Evaluation / benchmark positioning.** `s2n-bignum-bench` (verified metadata only here) exists as a low-level-code-reasoning benchmark derived from s2n-bignum's HOL Light proofs; do not claim first benchmark or first s2n-bignum-derived evaluation. Keep held-out/sealed-reserve discipline as integration practice, not as a new benchmark method.

7. **Receipt discipline.** Every external claim in the appended prior-art/novelty sections carries a fetched URL and access date, and no claim rests on a blog-only or unverified item. Evidence files stay well under 8 MiB.

---

## 4. Limits

- **Read-only positioning sweep.** No theorem was formalised, no checker was refined, no build/proof was run, and no Tekmerion metric changed.
- **Metadata vs full text.** arXiv entries were verified via the arXiv API metadata record (title/authors/dates/abstract) and abs-page HTTP 200; full PDF technical details were not audited. Repo entries (Bedrock2, Carcara, Vale, AlphaProof Code) were verified at official API/README/landing-page level; no source audit or build was performed.
- **Non-peer-reviewed item.** AlphaProof Code is a primary technical report/artifact site, not peer-reviewed; its figures were not reproduced and are not relied on.
- **Abstract-level results.** Numbers quoted from Trivet, R2C2, Zero-Trust, Keel, sail-x86 and AlphaProof Code are the cited authors' own abstract statements; none was independently reproduced.
- **Inaccessible pages.** ACM DL returned 403 to automated `curl`; records were verified through Crossref API and primary PDFs. The `imdea-software/ct-verif` repo path returned 404 and was omitted.
- **Scope cap.** Several metadata-verified candidates (listed in §2) were omitted from the 15-source synthesis; no claim rests on them.
- **No frontier-superiority claim.** Nothing here establishes that Tekmerion outperforms any prior system; comparisons are structural/positional only.

---

## 5. Changed files

- `research/receipts/xcii675-literature-sweep.md` (new, this receipt)
- `research/01-PRIOR-ART.md` (appended new dated section `## 2026-12-16 — frontier sweep after 0.5.5 (XCII.675)`; existing content untouched)
- `research/04-NOVELTY-REGISTER.md` (appended new dated section `## 2026-12-16 — capability-to-prior-art mapping after 0.5.5 (XCII.675)`; existing content untouched)

No `src/**`, tests, `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts, `research/sealed/**`, `research/axis-a/**`, or research-dashboard canonical files were modified.

## 6. Dashboard note

`python3 tools/research_dashboard.py --check` is expected to remain unaffected (this sweep changes neither `research/axis-a/` ledgers nor `TODO.md`). Verification output is recorded in the task report after the final check; if the dashboard reports a drift only from `TODO.md`, it is reported and left untouched per the task constraint.
