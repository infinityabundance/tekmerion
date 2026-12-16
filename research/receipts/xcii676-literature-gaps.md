# XCII.676 — filling two literature-sweep gaps (verified primary sources)

- **Date / access date:** 2026-12-16 (all fetches below occurred on 2026-12-16, UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `2764a19d2273510f56387ec67768c2ceef1ac250` (`2764a19`), working tree clean at start. No commit, push, tag, or branch switch was performed.
- **Task context:** T11.109.4 (review-intake literature gap fill after 0.5.5). No production source change was made. `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts, and existing sections of `research/01-PRIOR-ART.md` / `research/04-NOVELTY-REGISTER.md` were not edited; only the two appendices and this receipt were added.
- **Method / tools:** read-only `curl` / fetch against public URLs: the NeurIPS 2026 virtual poster page, the arXiv abstract and PDF (`2603.14628v2`), the official GitHub repository files and REST API for `kings-crown/s2n-bignum-bench`, `kings-crown/s2n-bignum-leaderboard`, and `theorem-labs/oss-verify-proofs`, raw documentation files in `theorem-labs/oss-verify-proofs` and `theorem-labs/rocq-linux-process-semantics`, the Anthropic research page, and the Theorem blog listing. `pdftotext` was used only to read the fetched arXiv PDF. Local `.bench/problems.json` was counted read-only. No builds, proof runs, Docker checks, or writes outside this repository.
- **Scope:** record the two gaps identified by the review — (1) s2n-bignum-bench baseline results and newer v1.1 results, and (2) the October 2026 Anthropic + Theorem RISC-V assembly verification work and its stated gaps. Literature verification and positioning only; **no new theorem, benchmark run, coverage row, independent reproduction, or frontier-superiority claim.**

> **No research-result / coverage / superiority claim.** All numbers below are quoted metadata/abstract statements of the cited primary sources (or counts of an inspectable artifact, marked as such). This receipt reports no Tekmerion measurement beyond the read-only local corpus count, and no claim that Tekmerion outperforms any cited system.

---

## 1. Verified source A — s2n-bignum-bench baselines and newer results

### A.1 arXiv paper (workshop paper)

- **Title:** *s2n-bignum-bench: A practical benchmark for evaluating low-level code reasoning of LLMs*
- **Authors (arXiv metadata):** Balaji Rao, John Harrison, Soonho Kong, Juneyoung Lee, Carlo Lipizzi.
- **Identifier / dates:** `arXiv:2603.14628v2` [cs.PL], submitted 2026-03-15 (v1), revised 2026-04-19 (v2); DOI `10.48550/arXiv.2603.14628`.
- **Venue / status:** arXiv record comments: *Accepted as a Workshop paper at AIPV 2026*. Not a peer-reviewed journal/proceedings statement verified here.
- **URLs:** https://arxiv.org/abs/2603.14628 ; PDF https://arxiv.org/pdf/2603.14628v2
- **Fetched evidence (2026-12-16):** abs page and PDF fetched successfully; PDF text read with `pdftotext` (7 pages).
- **Claims relied on:**
  - The benchmark packages **2,284** proof obligations from s2n-bignum in the v2 paper's reported snapshot (paper §1 and Table 1).
  - Paper §4 categories: bit-vector **311**, program-state **552**, functional correctness **859** (comprising **437 ARM** and **422 x86**), generic **562**.
  - Paper §5.2 / Appendix A.7 preliminary baseline: GPT-5.3-Codex through `codex-cli`, zero-shot, query-only, one answer per problem; medium effort **101 / 2,284 (4.4%)**, high effort **121 / 2,284 (5.3%)**. Paper category table reports **0 OK** for `fc arm` (437 total) and **0 OK** for `fc x86` (422 total) in both baseline modes.
  - The arXiv v2 PDF fetched on 2026-12-16 does **not** contain the figures `6.35%`, `10.26%`, `0/864`, `v1.1`, `2,622`, or `Grok`; those lines are not in this paper record.
- **Note on revision conflict:** the paper's 2,284-problem / 859-FC snapshot is a **third** revision, distinct from both the leaderboard's legacy 2,301 / 864-FC snapshot and the current 2,622 / 898-FC snapshot. These must not be mixed.

### A.2 NeurIPS 2026 poster abstract (source of 0/864 and v1.1 five-success line)

- **Title:** *s2n-bignum-bench: A practical benchmark for evaluating low-level code reasoning of LLMs*
- **Authors shown on the page:** Balaji Rao, Soonho Kong, Juneyoung Lee, Carlo Lipizzi (four names; John Harrison appears on the arXiv record, not on this page).
- **Venue / page:** NeurIPS 2026 virtual poster page, session listed on the page as **Wed, Dec 9, 2026 • 4:30 PM – 7:30 PM EST**, Hall C1 #A512.
- **URL:** https://neurips.cc/virtual/2026/poster/139651
- **Status:** conference poster abstract; citable conference artefact, **not** a peer-reviewed proceedings statement. The historical receipt `s2n-bignum-bench-abstract.md` already recorded this page (fetched 2026-11-22); it was re-fetched and matched on 2026-12-16 and is not modified.
- **Exact abstract text verified 2026-12-16:**

  > Under query-only prompting, GPT-5.3-Codex (xhigh reasoning effort) solves **6.35%** of the original 2,301 tasks in a single attempt, while GPT-5.3-Codex (high effort) solves **10.26%** within five sequential attempts with execution feedback. **None of the original baselines solves any of the 864 functional-correctness tasks.** A later evaluation on the refreshed v1.1 snapshot (2,622 tasks) records the first *five functional-correctness successes* (**Grok 4.6**), all among the smallest tasks, leaving substantial headroom.

- **Claims relied on:** 0/864 functional-correctness tasks solved by all original baselines on the original (legacy) 2,301-task version; v1.1 (2,622 tasks) first five functional-correctness successes, Grok 4.6, all among the smallest tasks.
- **Status caveats:** the 0/864 and v1.1 lines are **poster-abstract** claims; they are not in the arXiv v2 paper fetched. The v1.1 five-success line is not present in the public leaderboard inline data fetched (see A.4).

### A.3 Leaderboard repository README (category counts and version split)

- **URLs:** https://github.com/kings-crown/s2n-bignum-leaderboard ; raw README https://raw.githubusercontent.com/kings-crown/s2n-bignum-leaderboard/master/README.md
- **Fetched evidence:** page/README fetched successfully 2026-12-16; repository API reports default branch `master`, latest commit `c41c824cf45f24f8d18e0a46afb93b10bce01c52` (2026-09-25), repository contents on `master`: `.github`, `README.md`, `index.html`.
- **Claims relied on (verbatim/table):**
  - "Current evaluations use **2,622 problems**. Historical Pass@1 and Pass@5 results remain in the explicitly qualified **Legacy (2,301 problems)** view with their original denominators."
  - Category table:

    | Category | Legacy (2,301) | Current (2,622) |
    |---|---|---|
    | `generic` | 564 | 686 |
    | `program_state` | 555 | 601 |
    | `functional_correctness_arm` | 439 | 463 |
    | `functional_correctness_x86` | 425 | 435 |
    | `bit_vector` | 318 | 437 |

  - **Resolution of the 864 vs 898 relation:** legacy functional-correctness total = 439 + 425 = **864**; current/v1.1 functional-correctness total = 463 + 435 = **898**. Thus the poster's 864 and Tekmerion's pinned 898 are the **same category in two corpus revisions** (legacy 2,301 vs refreshed 2,622), not the same snapshot. The legacy view is explicitly qualified by the leaderboard as historical grading, not reevaluated on the current benchmark and not directly comparable across versions.

### A.4 Leaderboard page inline data (current published rows; access limit)

- **URLs:** https://kings-crown.github.io/s2n-bignum-leaderboard/ ; raw https://raw.githubusercontent.com/kings-crown/s2n-bignum-leaderboard/master/index.html
- **Fetched evidence:** both fetched successfully 2026-12-16. `index.html` contains `const INLINE_DATA = {...}` with:
  - `benchmarks.legacy-2301`: total 2,301, categories as in A.3.
  - `benchmarks.problems-24cb4b7d816b`: total 2,622, categories as in A.3, sha256 `24cb4b7d816b4f6d0a078dc16eb88a99827ddd35d4fd986d2bbf4b4098a308e8`.
  - **Legacy entries (six):** Codex-5.3-XHigh-Effort, Codex-5.3-High-Effort, Codex-5.3-Medium-Effort, DeepSeek-V3.2, Claude-Haiku-4.5, Qwen3.6-27B — each reports `functional_correctness_arm` solved **0** of 439 and `functional_correctness_x86` solved **0** of 425, i.e. **0 / 864** across all six legacy entries.
  - **Current v1.1 entries (three):** Claude-Haiku-4.5 (2026-09-24), GPT-OSS-120B (2026-09-24), DeepSeek-V3.2 (2026-09-25) — each reports FC-arm **0** of 463 and FC-x86 **0** of 435, i.e. **0 / 898** for those published entries.
  - **No Grok 4.6 entry is present** in the inline data fetched on 2026-12-16. The poster's five v1.1 FC successes are therefore **poster-abstract-only** in the public sources fetched here; they are not corroborated by the leaderboard data, and not contradicted either (they may concern an entry not published in the page snapshot). Treat as unverified independently.
- **Access failure:** the leaderboard README refers to `results.json`, but `https://raw.githubusercontent.com/kings-crown/s2n-bignum-leaderboard/master/results.json` returned **HTTP 404** (14 bytes, `404: Not Found`), and the GitHub contents API for `master` lists no `results.json`. The inline data in `index.html` was used instead.

### A.5 Relation to Tekmerion's pinned 898-task corpus (local count)

- **Local artifact (read-only count):** `.bench/problems.json` (43,805,343 bytes, mtime 2026-11-22) has **2,622** entries with categories `generic` 686, `program_state` 601, `functional_correctness_arm` 463, `functional_correctness_x86` 435, `bit_vector` 437; **functional correctness = 898**.
- This matches the leaderboard's current v1.1 categories exactly. Tekmerion's current pinned 898-task corpus is the **v1.1 functional-correctness subset** (ARM 463 + x86 435), not the legacy 864-task subset (439 + 425).
- The 864 → 898 difference is +24 ARM and +10 x86 tasks (34 added FC tasks) between legacy v1.0 and refreshed v1.1. The revision change is also why the poster's legacy 6.35%/10.26% (denominator 2,301) and v1.1 five-success line (denominator 2,622) cannot be compared to each other; the leaderboard explicitly marks the legacy view as not directly comparable across versions.
- This receipt makes no comparison between Tekmerion's accepted coverage and the benchmark's model-solved figures; the evaluation protocols and arms differ.

---

## 2. Verified source B — Anthropic + Theorem October 2026 RISC-V/assembly verification

### B.1 Primary announcement

- **Title:** *LLMs are making formal software verification feasible at a much larger scale*
- **URL:** https://www.anthropic.com/research/formal-verification
- **Published / modified:** page metadata `article:published_time` **2026-10-22T00:00:00.000Z**; `article:modified_time` **2026-11-20T18:45:25.849Z**. Page fetched successfully 2026-12-16.
- **Organisation / attribution:** page byline **Team: Frontier Red Team**; text says "In a collaboration with Theorem" and "Theorem, our collaborator on this project". An italic footnote-style line at the top lists names: Keane Lucas, Aengus Lynch, Luna Tong, Luke Champine, Zygi Straznickas, Dino Distefano, Harshikaa Agrawal, Evyatar Ben Asher, Cheru Berhanu, Ava Howell, Sami Jawhar, Chris Rohlf, Nickolai Zeldovich, Nicholas Carlini, Rajashree Agrawal, Jason Gross. (The page credits the team rather than labelling this line as an author list; record both facts.)
- **Type / venue:** first-party institutional research announcement (Anthropic, with Theorem). **Not peer-reviewed.** A bounded arXiv API query on 2026-12-16 for `all:"OSS-Fuzz" AND all:"Rocq"` and for `all:"RISC-V" AND all:"Anthropic"` returned no matching records; this was not an exhaustive search. The Theorem blog index lists the same item on 2026-10-22 with "With Anthropic" (https://theorem.dev/blog/).
- **Claims relied on (verbatim from fetched page):**
  - "Using Claude, we proved security properties at the assembly code level (RISC-V) in over 100 real-world open-source software libraries."
  - "Over the span of a few weeks, Claude successfully patched the bugs it found and then proved that there are no crashes on any input (up to 64 MB) for **239 entry points across 123 different OSS-Fuzz libraries**."
  - "These proofs operate on the compiled RISC-V instructions (i.e., executable binaries), and they comprise about **180 million lines of Rocq**, with a typical proof running to about **600,000 lines** to provide security guarantees on binaries with a median length of **18,000 RISC-V instructions**."
  - "These proofs are built by translating the RISC-V assembly code to a mathematical model using Theorem's RISC-V instruction and Linux process semantics."
  - Property proved: the spec is "the fuzz test won't crash for any input less than 64 MB" (including ASan crashes); at-fetch page says proofs currently assume "a single-threaded static binary with a fixed memory budget on a RISC-V CPU using Linux OS."
  - Release: "We're publishing a subset of these proofs so that anyone can verify and reuse them, along with the RISC-V and OS semantics." Also: "we are not releasing proofs that may reveal an unpatched bug in the open-source software."

### B.2 Stated gaps in the primary announcement

The task asks for specification validity, trusted base, x86/ARM coverage, and provenance. All are stated on the fetched Anthropic page or in the linked first-party Theorem artifacts:

1. **Specification validity / scope of the property.**
   - "**'Formally verified' does not mean 'bug-free.'** ... However, a proof checker can't tell you whether your spec matches reality. To match reality, the spec must correctly encompass and model everything about the real-world machine that the verified program runs on, including the CPU and operating system. When bugs show up in verified code, it's because the spec, or the assumed semantics of the machine, differs from reality."
   - "we proved that a crash never triggers for any input under 64 MB on many fuzzing entry points in Google OSS-Fuzz, including ASan crashes. However, ASan doesn't detect all memory safety bugs, and we didn't verify all the entry points for each library. Even if we had, the whole library wouldn't be covered by verifying all entry points (especially if there is dead code). Additionally, real programs might misuse the library, leading to memory corruption in the caller."
   - The same post notes a separate x86 zlib experiment proving the Linux kernel implementation implements RFC 1950 — functional correctness, not only no-crash — so "no functional correctness" is **not** a valid characterization of the whole programme, only of the 239-entry-point fuzz-to-no-crash campaign. The post also says fuzz specs can encode round-tripping, idempotence, algebraic laws, differential testing, self-consistency or equivalence to a reference, and "proving the test never crashes is equivalent to proving the property itself." Constant time is not addressed in this post (absence of a claim, not a claim of absence).
2. **Trusted base.**
   - Post: "the only artifacts that a developer needs to trust are: The formal models of RISC-V and of Linux processes; The exact theorem statements that were proved; The Rocq proof checker itself." Footnote 5 adds: "This technically also means we have to trust the hardware, OS, OCaml compiler that the Rocq proof checker relies on."
   - Linked Theorem artifact `docs/trust.md` (fetched 2026-12-16) lists in the trusted base: the Rocq 9.2.0 kernel (`rocq compile`, bytecode machine `vm_compute`), the allowed axioms list, LPS at the model commit of each statement, the scripted-driver counting premise, two definitions made in `Shapes.v`, copied classifier shapes from an unpublished LPS release, the ELF-to-image tools (`elf-snapshot`, `rocq-read-file` 0.0.2), `oft check`'s wrapper and `Print Assumptions` reading, and the statement text. It explicitly states what is **not** in the trusted base: "the compiler, the build, and any relation between a binary and its source code. A statement is about the bytes that its SHA-256 names."
   - Linked LPS repository `README.md` / `SCOPE.md` (fetched 2026-12-16) state: "The model is not complete. It models part of Linux, and it uses assumptions that it does not check. A proof is only as good as the model." Its supported system is native Linux on riscv64, stable v6.16–v6.18.46 (v6.18.46 commit `1f99e9ab...`), RV64GC; QEMU user mode is not supported; `SCOPE.md` lists assumptions the model does not check and open soundness gaps (e.g. R-a/R-b/R-c placement entries, stack floor, store-conditional gap) and precision gaps.
3. **x86/ARM coverage.**
   - Post: "Our proofs are about single-threaded, static RISC-V binaries linked against musl libc. However, most people run these libraries on x86 or ARM and dynamically link them against glibc. To close this gap, we'd need system models that more closely resemble deployed systems. For example, a step toward this would be generating accurate semantics for x86."
   - Post reports a separate x86 experiment: Claude wrote a formal spec of RFC 1950 (zlib format) and "proved that the zlib implementation in the Linux kernel correctly implements that spec" directly on the x86-compiled binary using Claude-generated (and heavily tested) formal semantics of the x86 ISA; repeated for half a dozen other widely used libraries. Footnote 7 says the authors cannot be sure the generated semantics themselves are perfect, report that single-stepping the semantics can boot an Ubuntu userspace on a Linux kernel, and that generating them identified hundreds of mistakes in official reference documentation plus a smaller number of hardware bugs.
   - Linked `oss-verify-proofs` README (fetched 2026-12-16): "It is about these binaries: static riscv64 programs, built with clang 20.1.8 against musl. It is not about the source code, and not about the x86-64 builds of OSS-Fuzz."
4. **Provenance / release / reproducibility.**
   - Post: publishing a **subset** of proofs, the trusted components, RISC-V and OS semantics; not releasing proofs that may reveal an unpatched bug; invites independent verification. The post also describes a bug-fixing loop in which Claude patched bugs it found and the spec was regenerated on the patched code; footnote 6 explicitly acknowledges reward hacking (Claude could rewrite the program to trivially never crash) and says patches were penalized, extra credit offered for proving changed inputs/how few, and patches logged and audited.
   - Linked `oss-verify-proofs/docs/origin.md` (fetched 2026-12-16): proofs were written by automated proving systems (language-model agents writing Rocq proof scripts); "A proof is accepted because the Rocq kernel checks it, not because of who or what wrote it." Each proof has a build record under `proofs/provenance/` giving upstream repository and commit, harness file, recipe/port manifest, compiler, builder image, static AddressSanitizer commit, compiler/linker flags, SHA-256 of each binary, and licences; a release gate rebuilds binaries from recipes/sources and compares SHA-256; weekly CI rechecks all proofs. `docs/origin.md` also states some proofs were adapted from proofs Anthropic licensed under Apache-2.0 or MIT, and that proofs first written against earlier builds were adapted to current binaries and LPS versions.
   - Linked `oss-verify-proofs/CITATION.cff` (fetched 2026-12-16): title "OSS Verify: proofs and theorem statements about OSS-Fuzz fuzz targets", type dataset, authors `Theorem Labs, PBC`, license MIT/Apache-2.0, message to cite the release and each statement as `project/harness/statement@r<revision>`; until LPS is released, revisions are provisional.

### B.3 Public artifact counts and differences from the announcement

- **Anthropic announcement (2026-10-22):** campaign **239 entry points across 123 different OSS-Fuzz libraries**; ~180 million lines of Rocq; typical proof ~600,000 lines; median binary ~18,000 RISC-V instructions. These are the authors' campaign figures (not independently reproduced here).
- **Public artifact repository at fetch (2026-12-16):** `theorem-labs/oss-verify-proofs` GitHub API reports created `2026-10-22T17:20:28Z`, default branch `main`, latest commit `a0df729f686a98af36e0b1d03745a06f9b40ffe0` (2026-12-14, release `2026.12.2`, release.yaml date 2026-12-13). `README.md` states **"104 entry points in 34 libraries have proofs"**; the generated `index/PROOFS.md` has matching 104 entry-point rows across 34 libraries. `README.md` also reports release-wide statement counts: **20,759 statements: 795 proved, 58 known false (56 counterexamples, 2 false (witnessed)), 9 suspected false, 478 blocked by the model, 19,419 open**, and **306 halts statements**; those count statements, not entry points.
- **No reconciliation is claimed.** The 239/123 is the campaign figure in the October announcement; 104/34 is the public artifact count on 2026-12-16. The announcement says a subset is published and that some proofs are withheld; this receipt does not assert that all 239 map to the repository or why the counts differ. Use each with its own scope/source and date.
- **Trusted-base / model details pinned in the public artifact:** release.yaml pins Rocq 9.2.0, default LPS commit `c0dd863a0f8f307beca7f2ee5cb4d7686a875779`, checker image digest `ghcr.io/theorem-labs/oss-fuzz-theorems-checker@sha256:dbe610615b7e22cf20e45ac04c0740b05ce9d1ad4211006abf546f845fc3f12f` (with five fuzz targets at their own LPS commit `3de439eaddb1`). The repository README says proofs are about static riscv64 binaries built with clang 20.1.8 against musl, not source and not x86-64 builds.

---

## 3. Conflicts / uncertainties recorded

1. **864 vs 898 vs 859 — three benchmark revisions.**
   - Legacy leaderboard / NeurIPS poster: 2,301 total; FC = 439 ARM + 425 x86 = **864**. Poster says all original baselines solve **0/864**; leaderboard legacy inline rows corroborate 0/439 + 0/425 for all six legacy entries.
   - Current leaderboard / local pinned `.bench/problems.json`: 2,622 total; FC = 463 ARM + 435 x86 = **898** (the pinned 898-task corpus).
   - arXiv v2 workshop paper: 2,284 total; FC = 437 ARM + 422 x86 = **859**; baseline GPT-5.3-Codex medium 101/2,284 (4.4%), high 121/2,284 (5.3%), with 0 OK on both FC categories.
   - The revisions are **not interchangeable**; the leaderboard explicitly says legacy is not directly comparable across versions. Any citation must state total, FC count, source, and version together.
2. **Poster vs arXiv paper figures.** 6.35% single-attempt, 10.26% five-attempt-with-feedback, 0/864, and v1.1 five FC successes (Grok 4.6) appear only in the NeurIPS poster abstract; they are absent from the fetched arXiv v2 PDF, which reports 4.4%/5.3% on 2,284. Do not attribute the poster figures to the paper.
3. **v1.1 newer results not corroborated in leaderboard data.** The public leaderboard inline data fetched 2026-12-16 contains three current-version entries all with 0 FC (0/898) and no Grok 4.6 entry; the poster's five FC successes remain poster-abstract-only. Also the README-referenced `results.json` is absent from the default branch (HTTP 404 on raw fetch); the inline data in `index.html` was used.
4. **Author/count differences.** NeurIPS page lists four authors (omits John Harrison); arXiv v2 metadata lists five. Anthropic page byline is the team Frontier Red Team; the 16 names appear in an italic footnote, not a labelled byline. Public proof repo count (104 entry points / 34 libraries at 2026-12-16) differs from the October campaign figure (239 / 123); units and publication subset differ, and no reconciliation was attempted.
5. **Artifact volatility.** The Theorem proof repo and LPS repository are actively updated (latest commits 2026-12-14 and release 2026.12.2); README/SCOPE/trust counts and model commits fetched on 2026-12-16 may not equal the October 22 snapshot. No historical snapshot at 2026-10-22 was fetched; this receipt records the fetch-date state.
6. **No peer review / no independent reproduction.** Both the Anthropic/Theorem announcement and the benchmark poster/workshop paper are not peer-reviewed journal/proceedings results verified here. No proof was rechecked, no Docker/checker run, no benchmark run, and no build was performed. The `oss-verify-proofs` count/table is repository metadata, not an audit of proof checking.

---

## 4. Design consequences (positioning, no frontier-superiority claim)

1. **Always version-qualify benchmark numbers.** In any Tekmerion document or claim, write `0/864` only as "legacy v1.0 functional-correctness (2,301-task revision), NeurIPS 2026 poster abstract, corroborated by legacy leaderboard rows"; write `898` only as "v1.1/current functional-correctness subset (463 ARM + 435 x86) of the 2,622-task revision"; and never mix 2,284 / 2,301 / 2,622 or 859 / 864 / 898. The pinned local `.bench/problems.json` matches the 2,622/898 split.
2. **Separate poster-only from leaderboard-verified.** The v1.1 five FC successes (Grok 4.6, smallest tasks) is a poster-abstract statement not present in the public leaderboard inline data fetched; treat it as unverified independently and do not present it as a leaderboard measurement. Record the `results.json` 404/absence as an access limitation.
3. **Machine-code verification at real-world scale is prior art.** Anthropic + Theorem (October 2026, first-party announcement + public Rocq artifacts for OSS-Fuzz RISC-V binaries; separate x86 zlib functional-correctness experiment) join s2n-bignum/HOL Light, Fiat-Crypto, Jasmin, Bedrock2, Vale, sail-x86, and AlphaProof Code as prior art. Tekmerion cannot claim machine-code-level verification, binary-level proof, proof-checker-checked compilation, or proof-scale/volume as novel. The scope and specifications differ (Tekmerion targets exact residual-driven proof construction/repair for named s2n-bignum object-code slices with its evidence lifecycle; Anthropic/Theorem targets OSS-Fuzz entry points under LPS/RV64GC and Linux process semantics).
4. **Trusted-base and model-version discipline are prior art too.** The public artifacts pin Rocq version, LPS commit, checker image digest, allowed axioms, binary SHA-256s, build records, and weekly rechecks. Tekmerion's frozen-engine digests, checker identity, and admission/revocation discipline should be positioned as an integration inside its evidence lifecycle, not as newly invented provenance or checker pinning. Do not claim novelty for SHA-256 binary pinning, provenance records, or trusted-base enumeration.
5. **Specification validity caveat is generic, not specific to Tekmerion.** Both systems prove properties relative to a formal specification and a semantic model; Anthropic/Theorem explicitly say "formally verified does not mean bug-free", ASan doesn't detect all memory-safety bugs, not all entry points were verified, callers are out of scope, and LPS has documented assumptions/soundness gaps. Tekmerion's specs/model assumptions must be stated with the same honesty; no claim of absolute bug-freedom.
6. **No "no functional correctness / no constant time" overgeneralization.** The 239-entry-point campaign is crash-freedom/no-sanitizer-error over RISC-V binaries, but the same programme reports a separate x86 zlib RFC 1950 functional-correctness proof and notes fuzz specs can encode functional laws. Constant time is not addressed in the post. Neither statement is a claim by Anthropic/Theorem that constant time is out of scope in general.
7. **Provenance and release subset.** When citing Anthropic/Theorem, cite the October announcement for the 239/123 campaign and the 2026-12-16 public repo for 104/34 proved entry points (and 20,759 statements / 795 proved); do not collapse them into one count. Note the bug-patching loop and reward-hacking controls as part of the stated provenance/caveat.

---

## 5. Changed files

- `research/receipts/xcii676-literature-gaps.md` — this receipt (new).
- `research/01-PRIOR-ART.md` — appended dated section `## 2026-12-16 — gap fill after 0.5.5 (XCII.676)` only (no prior content altered).
- `research/04-NOVELTY-REGISTER.md` — appended dated section `## 2026-12-16 — gap fill after 0.5.5 (XCII.676)` only (no prior content altered).
- No production source change; `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts, and existing prior-art/register sections were not edited.

---

## 6. Honesty / limits

- **No empirical comparison, no reproduction.** Nothing here reproduces the benchmark baselines, the v1.1 Grok result, or any Anthropic/Theorem proof; no proof checker, Docker image, build, or benchmark was run. All source claims are quoted from fetched primary/secondary artefacts.
- **Primary vs secondary status.** The Anthropic research page is a first-party institutional announcement (not peer-reviewed); the Theorem repos/docs are first-party public artifacts (not an audited proof run); the benchmark NeurIPS page is a poster abstract (not proceedings); the arXiv record is a workshop paper (v2). No peer-reviewed journal/conference paper for either item was found/verified in this bounded sweep.
- **Boundaries of verification.** URLs were fetched read-only on 2026-12-16; HTTP 404 for `results.json` is recorded; no other access failure occurred on the cited fetches. The arXiv API search was bounded and returned no matching records; absence here means "not found in this bounded sweep", not "does not exist".
- **Counts are source-reported, not measured**, except the read-only local `.bench/problems.json` count (2,622 total; 898 FC), which matches the leaderboard README current categories. Repository table row counts (104 entry points / 34 libraries) were checked from `index/PROOFS.md` metadata; proof checking was not rerun.
- **No new mathematical claim and no frontier-superiority claim.** Both appendices are positional only; Tekmerion's only candidate distinction remains the integration hypothesis already stated in XCII.658 and XCII.675.
