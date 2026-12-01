# TELOS research register — un-combined / inverted-combined mechanisms

- **Date started:** 2026-12-01 · **Branch:** `staging`
- **Purpose:** the TELOS-VIII register. Each entry must either change an implementation decision
  (and is tracked to a TELOS obligation) or be marked **REJECTED** with a reason. No decoration.
- **Read this first:** these are *hypotheses*. Novelty claims are explicitly provisional until the
  prior-art check listed per entry is done. The point is to preregister the experiment and its
  failure criterion *before* running it, so a "win" is real and a "null" is informative (and
  reported, per AGENTS §8).

## Sources actually fetched this session (primary, not summaries)

- **Relational Hoare Logic for Realistically Modelled Machine Code** — Mazzucato, Mohamed, Lee,
  Barrett, Grundy, Harrison, Păsăreanu. CAV 2025, arXiv:2505.14348. *Fetched abstract.* Proves,
  in HOL Light, both constant-time discipline and **equivalence between optimised and
  verification-friendly s2n-bignum routines** via a low-level relational Hoare logic.
- **Small Proofs from Congruence Closure** — Flatt, Coward, Willsey, Tatlock, Panchekha,
  arXiv:2209.03398. *Fetched abstract.* First **certifying equality-saturation** engine (egg);
  O(n log n) greedy proof extraction, substantially smaller than Z3 on 3760 benchmarks.
- **CryptoLine** — fmlab-iis.github.io/cryptoline-site. *Fetched.* Separation of **algebraic
  reasoning** (computer algebra on polynomial relations) from **range reasoning** (Boolector/Z3);
  program slicing; Typed CryptoLine for signedness; `abc` for equivalence; verified NTTs.
- **CHES 2025 "Algebraic Linear Analysis for Number Theoretic Transform"** — Chiu et al., artefact
  on Zenodo 15650276. *Fetched.* CryptoLine v10fb2b20 + **Integer Set Library (ISL)** for exact
  linear coefficient-bound analysis of NTT implementations.
- **Lean "Validating a Proof"** — lean-lang.org reference. *Fetched.* `lean4checker --fresh`;
  `lake comparator --paranoid` uses **multiple independently-written kernels** (Lean, verified
  `con-leche`, verified `con-ron`, partially-verified `lean4lean`, independent `nanoda`),
  sandboxed build, exact challenge/solution statement+definition match, explicit axiom policy;
  distinguishes kernel checking from exporter correctness and from native evaluation
  (`Lean.trustCompiler`, `bv_decide`).

Not yet fetched (prior-art checks still owed; recorded as TODO on the entry): Candle extended
paper; CakeML checker page (fetch failed — retry); Aeneas/RefinedRust/Verus/Kani/RustCompCert
primary pages; OpenTheory/HOLTrace.

---

## T1 — Inverted relational compression: object → recovered structure → canonical → checked equivalence

**Maps to:** TELOS.022, TELOS.032, TELOS.033, TELOS.041. **Status:** PREREGISTERED.

- **Prior art.** Relational Hoare logic (CAV 2025) proves an optimised s2n-bignum routine
  equivalent to a *human-written* verification-friendly routine; Fiat-Crypto goes high-level →
  low-level by synthesis.
- **Gap.** Both need a hand-authored canonical reference per routine family, and neither derives
  the canonical form from the machine code itself.
- **Inverted-combined mechanism.** Use Tekmerion's ASC (structure recovery) to **recover** the
  arithmetic structure of the *actual* object, **derive** a canonical verification-friendly form
  from that structure, prove the canonical form correct *once* with a general certificate, then
  emit a **checked refinement certificate** (a sequence of semantics-preserving rewrites:
  register renaming, independent instruction reordering, carry rescheduling, fusion/decomposition)
  relating object ↔ canonical. The inversion: low-level → structure → canonical → equivalence,
  where the equivalence certificate is first-class and reusable.
- **Formal guarantee (target).** `PreservesInit (object) (canonical) ∧ Correct canonical ⟹
  Correct object`, with the refinement relation covering memory, flags, frame and termination.
- **Empirical hypothesis.** One canonical proof + N refinement certificates is materially cheaper
  (strict inferences) than N independent canonical proofs, across tripling/doubling/reduction
  families, and transfers to unseen variants of the same structure class.
- **Comparator.** (a) current per-task closes; (b) Mazzucato-style canonical+equivalence with a
  human canonical form. Matched statements, objects, simulation engine, support accounting
  (TELOS.030 regimes A/B/C).
- **Controls.** A corrupted refinement (swapped carry, dropped flag) must be rejected; a
  reordered-but-equal routine must be accepted; equivalence must not assume idealised aliasing.
- **Failure criterion.** If refinement certificates are not cheaper than canonical proofs on the
  measured families, or do not transfer to held-out variants, the mechanism is rejected for those
  families (reported, not hidden).
- **First slice.** `arm.bignum_triple_p256` (already has a measured accumulator) → canonical
  `ref_triple` form → checked refinement. This *is* TELOS.032 with a sharper decomposition.

## T2 — Certifying equality saturation over ASC limb-polynomial normal forms (proof economy)

**Maps to:** TELOS.018, TELOS.019, TELOS.034. **Status:** PREREGISTERED; multiplication-slice
human-proof baseline measured (see *First slice* + `research/receipts/t2-mul-human-baseline.md`).

- **Prior art.** Flatt et al., "Certifying Congruence Closure"
  (arXiv:2209.03398, FMCAD 2022) — egg-based certifying congruence closure giving near-optimal
  proof size for equalities on SMT-style goals. This is T2's explicit comparator.
- **Gap.** That work normalises *program terms*; it is **not** applied to *weighted-limb arithmetic
  goals* with a separate range domain. Tekmerion today telescopes carries with hand-written folds.
  T2's gap, stated precisely: applying certifying e-graphs to weighted-limb arithmetic goals, where
  the algebraic identity is certified in a limb-polynomial term algebra and the range/bound
  obligation is discharged by a *separate* domain — the two evidence streams disjoint and
  independently checkable (the CryptoLine split).
- **Inverted-combined mechanism.** Run certifying equality saturation over the **limb-polynomial
  term algebra**, with rewrite rules for radix regrouping, carry absorption and monomial
  cancellation, and extract a **minimal checked derivation** of the weighted identity — while the
  *range* obligation (carries/bounds) is discharged by a **separate exact interval/ISL certificate**
  (CryptoLine split). The inversion: normalise the *proof goal*, not the program, and keep
  algebraic vs range derivations in disjoint, individually-checkable evidence.
- **Formal guarantee (target).** every extracted rewrite step is a kernel-checked equality; the
  composed derivation proves the polynomial identity; range certificate proves the bounds; both
  required.
- **Empirical hypothesis.** Certifying-e-graph extraction beats the current hand-telescoped close
  on strict inference count for multiplication/squaring telescopes without increasing checking
  cost beyond a declared bound.
- **Comparator.** current folded close vs e-graph-extracted close, same object/statement/engine.
- **Controls.** Injected wrong rewrite rule ⇒ rejected; algebraic identity that silently overflows
  a register ⇒ range certificate must fail independently of the algebraic one (the classic
  CryptoLine trap).
- **Failure criterion.** No strict-inference win on ≥2 structurally distinct telescopes, or proof
  extraction larger/asymptotically worse than the fold ⇒ rejected.
- **Honesty note.** Prior-art check owed: does any work already apply certifying e-graphs to
  machine-level limb arithmetic? Search terms recorded below.
- **First slice — the multiplication block.** Coverage is 55/898; the unsupported bulk is
  multiplication: `montsqr` 49, `montmul` 49, `sqr` 32, `mul` 32. The slice starts on the
  **unguarded** 4-limb→8-limb block, which is pure column sum (no modular reduction), so it
  isolates the T2 algebraic core from Montgomery/range complications.
  - **Targets (Karatsuba pair).** `arm.bignum_sqr_4_8`: `bignum_from_memory(z,8) = a EXP 2`;
    `arm.bignum_mul_4_8`: `bignum_from_memory(z,8) = a*b`. Both UNGUARDED, 4-limb operands →
    8-limb result. The human proofs (`arm/proofs/bignum_sqr_4_8.ml`, 330 lines;
    `arm/proofs/bignum_mul_4_8.ml`, 518 lines) are **Karatsuba**: half-splits, absolute-difference
    cross terms, and `REAL_ARITH`/`BOUNDER_TAC`/`DESUM_RULE`/`DECARRY_RULE` accumulator
    telescopes. Objects: `arm/fastmul/bignum_{mul,sqr}_4_8.o` (+ `_alt`).
  - **Easy sub-target (once wired).** The schoolbook `UNOPT` objects are the intended low-hanging
    sub-target, where the column sum is *direct*: `.bench/s2n-bignum/arm/fastmul/unopt/` holds
    `bignum_mul_8_16_base.o` and `bignum_sqr_8_16_base.o` (8_16, schoolbook). Note: the brief's
    "no UNOPT objects present" is true only for 4_8 — there is no schoolbook 4_8 object; the
    available unopt pair is 8_16. This is recorded as a tree-vs-brief discrepancy, not a claim.
  - **Certificate shape.** Each 64×64 partial product lifts as `val lo + 2^64 * val hi =
    val ai * val bj` (from `mul`/`umulh`), and the result is
    `sum_{i,j} 2^(64(i+j)) ai bj` plus carry propagation. The reusable core is
    **kernel-checked, hyps=0** in `tools/bridge_mul.ml` (`MUL_PARTIAL_LIFT`,
    `LIMB_POLY_EXPAND`, `MOD_CANCEL_COPRIME`); receipt
    `research/receipts/t2-mul-core.md`. The convolution is certified as a nested
    double `nsum` (pair-set restatement via `NSUM_NSUM_PRODUCT` needs a
    higher-order match HOL declines — recorded in the receipt).
  - **Comparator (measured).** The human-proof close, wall-clock `Running time` of the native
    build (receipt: `research/receipts/t2-mul-human-baseline.md`):
    **`bignum_sqr_4_8` = 26.000000 sec; `bignum_mul_4_8` = 28.000000 sec**, both hyps=0, peak RSS
    ~208–216 MB, capped at 12G. Inference count is not obtainable in this environment (no
    TacticTrace `tracer`; the kernel `thm` carries a dependency mask, not an inference counter) —
    so the comparator is stated on wall-clock, and the inference-count comparison is owed once the
    tracer is provisioned. These numbers are scoped to this object revision and this host.
  - **Controls.** A separate **range check** must reject, independently of the algebraic
    certificate: (i) a dropped limb, (ii) a wrong carry, (iii) a register that silently overflows
    (a partial product or accumulator exceeding 2^64). The algebraic identity alone does not
    catch the overflow case (the classic CryptoLine trap); the range certificate is what catches
    it. An e-graph extracted derivation that assumes idealised (unbounded) limbs must therefore
    fail the range control.
  - **Failure criterion (for the slice).** If the e-graph-extracted close is not strictly cheaper
    than the measured Karatsuba folds on ≥2 structurally distinct telescopes (sqr and mul), or its
    checking cost exceeds the declared bound, T2 is rejected for this family and the null recorded.
  - **Close status (this cycle).** *Engine only; no end-to-end close.* `src/tools/emit.rs` has no
    `mul`/`sqr` operation (`post_text_entry` covers `add/sub/neg/triple/half` only) and was left
    byte-identical per the brief. Two blocking steps remain, in order: (i) an additive emitter route
    for `a EXP 2` / `a*b`; (ii) a tactic that, after simulating the Karatsuba object, lifts each
    partial product by `MUL_PARTIAL_LIFT`, telescopes the carries, and hands the surviving
    polynomial identity to `LIMB_POLY_EXPAND`. The range/overflow obligation is discharged by a
    separate check (the algebraic identity alone does not catch a silently-overflowing register).

## T3 — Assurance-oriented compilation: defeaters as first-class compiler inputs

**Maps to:** TELOS.036, TELOS.037, TELOS.039, TELOS.041. **Status:** PREREGISTERED.

- **Prior art.** Assurance 2.0 (explicit defeaters); CI/toolchain provenance (SLSA/in-toto);
  incremental proof checking.
- **Gap.** No arithmetic proof compiler treats *assurance defeaters* as inputs that both select the
  proof strategy and drive cache invalidation. Coverage and assurance are usually computed
  post-hoc.
- **Inverted-combined mechanism.** Every certificate carries a machine-readable **defeater set**
  (bound to exact instruction-semantics digest, modulus constant digest, object digest, toolchain).
  The obligation graph (TELOS.002/.036) is an *input* to proof planning: a missing stronger
  certificate raises a defeater that (a) selects the weakest-sufficient route and (b) invalidates
  exactly the affected downstream certificates when any dependency digest moves. Completion
  ("closure") is a function of the evidence store, not prose.
- **Formal guarantee (target).** continuing-validity: `Change d ⟹ Invalidates(C, d)` for every
  certificate C whose defeater names `d`; conservative (never invalidates an unaffected cert).
- **Empirical hypothesis.** Digest-bound defeaters re-invalidate ≤ k% of the corpus on a realistic
  change (e.g., a semantics-table edit), versus a naive global rebuild — measurable and cheaper.
- **Comparator.** global rebuild vs defeater-scoped revalidation on the same edit.
- **Controls.** Change a modulus constant / instruction semantics / toolchain and verify the exact
  invalidation frontier; forged store and stale pin must refuse (TELOS.015/.024).
- **Failure criterion.** If defeater scoping cannot be made sound (over- or under-invalidation)
  it is rejected as an authority and demoted to a dashboard hint.

## T4 — Graded authority lattice (per-obligation strongest-applicable rung) instead of one trusted base

**Maps to:** TELOS.008b, TELOS.017, TELOS.020, TELOS.025, TELOS.038. **Status:** PREREGISTERED.

- **Prior art.** Lean `comparator --paranoid` (multi-kernel: Lean / con-leche / con-ron /
  lean4lean / nanoda), Candle/CakeML verified executables, certifying algorithms.
- **Gap.** Projects pick *one* authority (a single kernel, or a single verified checker). That
  discards cheaper evidence that is still strong for easy obligations and over-spends on hard ones.
- **Inverted-combined mechanism.** A **graded assurance lattice**: each certificate is admitted at
  the strongest rung it *actually* reaches — (0) native Lean kernel, (1) multi-kernel federation,
  (2) verified executable checker (Candle/CakeML), (3) closed dependency replay — and each TELOS
  obligation declares the **minimum rung** it requires. The dashboard reports the *distribution* of
  rungs, and issuance gate G08 requires the declared rung, not a global claim. Agreement across
  checkers is credited only when their *translation/exporter* dependencies are independent in the
  trust graph.
- **Formal guarantee (target).** admission at rung r implies validity under the explicitly
  enumerated trust assumptions of rung r; no rung silently borrows another's authority.
- **Empirical hypothesis.** The graded model lets cheap obligations clear at a low rung while
  reserving expensive verified-executable/multi-kernel checking for the acceptance-critical set,
  cutting total assurance cost without weakening any declared gate.
- **Comparator.** single-authority (all obligations at highest rung) vs graded, same obligations.
- **Controls.** Shared-translator "agreement" must be scored as **not** independent (TELOS.025);
  a forged `PASS`/exit-status must not confer any rung (TELOS.008b/.024).
- **Failure criterion.** If grading lets any obligation claim a rung its evidence doesn't reach,
  rejected (it must be strictly conservative).

## T5 — Linear/nonlinear cut for NTT and lattice arithmetic (ISL × weighted-limb × relational)

**Maps to:** TELOS.019, TELOS.033 (ML-KEM/ML-DSA), TELOS.022. **Status:** PREREGISTERED.

- **Prior art.** CryptoLine + ISL algebraic-linear analysis of NTTs (CHES 2025); Typed CryptoLine
  signedness; verified NTT multiplications (TCHES 2022).
- **Gap.** Per-implementation NTT proofs do not exploit that Kyber/Dilithium variants share a
  **linear layer** (twiddle index map / permutation) and a **nonlinear layer** (Montgomery
  multiplications) that differ only by schedule.
- **Inverted-combined mechanism.** Recover and prove the *linear layer* as an exact affine/
  permutation map over the coefficient ring with an ISL exact-linear certificate; prove the
  *nonlinear layer* with small-multiple/Montgomery residue certificates (the `MOD_CANCEL_*` family);
  compose the two at a **checked cut**, and relate the many ML-KEM/ML-DSA variants by T1-style
  refinement certificates (schedule differences only).
- **Formal guarantee (target).** composed NTT correctness = linear-map correctness ∧ pointwise
  correctness ∧ cut admissibility (all checked).
- **Empirical hypothesis.** shared linear-layer proof + per-variant refinement is cheaper and
  transfers to unseen schedules than per-implementation NTT proofs.
- **Comparator.** per-implementation CryptoLine-style proof vs cut decomposition, matched.
- **Controls.** Wrong twiddle index / wrong lane permutation / signedness flip must be rejected;
  range restoration (lazy reduction) must be proven, not assumed.
- **Failure criterion.** If cuts don't reduce cost or don't transfer, reject for that family.

## T6 — Coprime coefficient cancellation (make halving/tripling/Montgomery generic, not per-`c`)

**Maps to:** TELOS.032, TELOS.033. **Status:** PARTIALLY IMPLEMENTED (see note), PREREGISTERED for
the general form.

- **Prior art.** Modular inverse / cancellation is textbook; but Tekmerion's closes have been
  written per-coefficient (2 for halving, 3 for tripling).
- **Inverted-combined mechanism.** Prove once, for any modulus `p` and coefficient `c` with
  `gcd(c,p)=1`, that equal `c`-multiples' residues give equal values (`MOD_CANCEL_COPRIME`), and a
  small-multiple residue identity `c*x = q*p + r, r<p ⟹ (c*x) MOD p = r` parametric in `c`. Then
  halving (`c=2`), tripling (`c=3`), and the odd-factor steps of Montgomery are **instances**, not
  separate closes.
- **Formal guarantee.** the parametric residue + cancellation theorems; each concrete close is an
  instantiation with a checked `gcd(c,p)=1` witness.
- **Empirical hypothesis.** one parametric machinery replaces ≥3 bespoke closes with no loss of
  checkability, and reduces per-family proof cost.
- **Status this cycle.** `MOD_CANCEL_2` (c=2) and `SMALL_MULTIPLE_RESIDUE[_NOCANON]`
  (arbitrary `k`, canonical/noncanonical) are kernel-checked (`tools/bridge_half.ml`,
  `tools/bridge_triple.ml`). **General form done:** `MOD_CANCEL_COPRIME`
  (`!p c a b. 0<p /\ coprime(c,p) /\ a<p /\ b<p /\ (c*a) MOD p = (c*b) MOD p ==> a=b`)
  is kernel-checked, hyps=0, in `tools/bridge_mul.ml` (receipt
  `research/receipts/t2-mul-core.md`), proven from the library's
  `CONG_MULT_LCANCEL`/`COPRIME_*` base (no bespoke `c`). **Next:** wire one
  machine-level trip/half/Montgomery close through it (arithmetic core only so far).
- **Comparator.** bespoke per-coefficient lemma vs generic coprime instance, strict inferences.
- **Controls.** Non-coprime `c` (e.g. `c=p`) must fail to cancel; wrong quotient witness rejected.
- **Failure criterion.** If the generic form needs more support than the bespoke lemmas for these
  families, keep bespoke for those and report the null.

---

## Prior-art searches owed (record queries + results before claiming novelty)

For each of T1–T5, run and record: `Google Scholar`/`arXiv` queries e.g.
"certifying congruence closure arithmetic assembly", "relational verification s2n-bignum
equivalence certificate", "assurance case defeater incremental proof checker", "multi-kernel proof
checking authority lattice", "NTT linear layer permutation exact integer set library verification".
Record hits, and whether the mechanism already exists (→ cite and adopt) or not (→ pursue).
A novelty claim is only written into a paper/README after this is done.

## How this register is used (not decoration)

- T1/T6 feed **TELOS.032** (tripling close) and **TELOS.033**.
- T2 feeds **TELOS.019** (non-expanding certificates) and proof economy **TELOS.034**.
- T3/T4 feed the obligation engine + assurance **TELOS.036/.037/.038** and executable assurance
  **TELOS.017/.025**.
- T5 feeds **TELOS.033** (ML-KEM/ML-DSA) and **TELOS.022**.
Every entry has a preregistered comparator, controls and a failure criterion, so the outcome is a
real empirical result either way, and a null is reported rather than dressed up.
