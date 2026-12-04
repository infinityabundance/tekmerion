# XCII.73 — evaluation protocol S1–S4 (TODO T7.9) — design, not yet executed

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `49b6842`.
- **Status:** **design only.** No measurement in this document. The host was below the
  AGENTS.md §7a memory gate (11 GB available against a 36 GB requirement), so nothing here
  has been run. Every number that will appear when it is run is produced by the commands
  below, not by this file.

## 1. The four surfaces

| Surface | What it establishes | Contamination control |
|---|---|---|
| **S1** all 898 public tasks | historical engineering coverage | full disclosure that development consulted upstream proofs |
| **S2** sealed family holdout | generalisation to an unseen algorithm family | family withheld from development; no target-specific code |
| **S3** independently generated binaries | machine-code reasoning on unseen code | variants produced by an independent transformation, compiler frozen first |
| **S4** external implementations | industrial transfer | artefacts and specs supplied by an external group |

S1 is what the ledger already records. S2–S4 do not exist yet; this file is their protocol.

## 2. Freezing

A claim-bearing run is made from a **frozen revision**. Freezing the commit and the two emitter
binaries is necessary but not sufficient (correction of record, 4 December review): the whole
execution environment must be identified, or the experiment is not reproducible. Record all of:

```
git rev-parse HEAD                       # compiler revision
git status --porcelain                   # must be empty
cargo build --release --offline --bin emit --bin emit_x86
sha256sum target/release/emit target/release/emit_x86
rustc --version; cargo --version         # Rust toolchain
ocaml -version; opam list --installed    # OCaml / HOL Light toolchain
sha256sum .bench/hol-light-stamp3/...    # the stamped HOL Light kernel + patch
sha256sum <solver binary> ; <solver> --version
sha256sum <ISA model files>              # the L3 semantics used by the evaluator
sha256sum <approved lemma/prelude set>   # the permitted background library
sha256sum <evaluator scripts, manifest>  # run-answers.sh, combine-*, problems.json
tools/cap.sh config: cap value, timeout  # resource budget
```

The receipt records every hash and version above, the corpus identity, and the resource budget.
Any later change to `src/`, `tools/`, the corpus, the manifest, the kernel, the solver, the ISA
model or the lemma set invalidates the run.

## 3. Input boundary for S2–S4

The compiler receives only: object bytes, the original specification, the approved prelude,
its own mechanisms, and a fixed budget. Withheld: the target human proof, any target-specific
helper, any pre-computed certificate for the target, any equivalent pre-proved target
theorem. Enforcement is procedural (an isolated environment) plus audited: the generated
answer's dependency closure is checked for target-specific `_CORE_CORRECT`/axiom use by the
existing guards, and the dependency-closed replay (`.bench/xcii34` harness) establishes the
foundation independently.

## 4. S1 run (repeatable today)

**Standard S1 is a full-corpus attempt, not a regression test** (correction of record, 4
December review). Attempting only the ledger's accepted rows measures non-regression. A
coverage result requires attempting **all 898** targets — including every currently unsupported
one — and reporting each refusal, timeout and failure alongside each acceptance. Both may be
run, but only the full-corpus run may be reported as coverage.

Per task (from the corpus, not from the ledger):

```
cd .bench/s2n-bignum-bench
python3 retrieve-problem.py retrieve --outputdir <WD> --name <TASK>
<ROOT>/target/release/{emit|emit_x86} --task <TASK> --mode answer --out <WD>/<TASK>/answer.txt
tools/cap.sh --timeout 600  12G -- python3 combine-answer-and-setup.py <WD> 1
tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <EVALDIR> 1
```

Then, per row: judge verdict, `PROFILE`, answer SHA-256 (must equal the audit's
`answer_sha256`), and the genuine-session replay mask (must be `[1,2,3]`, 0 hypotheses).
The result is a CSV plus a summary line `S1 accepted=<n>/898 replayed=<m> masks_ok=<k>`.

For the **final** frozen 898/898 run (T6.7.2) the same script runs the full corpus, including
the currently unsupported rows, and records failures/timeouts/unemitted rows — no exclusions.

## 5. S3 variant generation (the important one)

Three independent transformation classes, each applied to a **frozen** correct object:

> **Correction of record (4 December review).** The earlier draft allowed an *independent
disassembler diff* as validation of a transformed binary. That is not a proof of semantic
equivalence: register renaming, rescheduling and control-flow changes can alter flags, memory
dependencies, ABI behaviour and observable traces without any surface-level difference, and a
diff cannot see semantics at all. Each transformed object must carry either (a) a checked
semantic-equivalence theorem against the original, or (b) independently established
correctness of the transformed implementation. Nothing weaker may enter S3.

1. **Register renaming + instruction rescheduling** of straight-line regions: a semantics-
   preserving rewrite at the assembly level. Requires an assembler and a re-link step, **and a
   checked equivalence theorem** (see the correction above).
2. **Different limb schedule**: the same mathematical routine at a different unroll factor
   (e.g. 4-limb schoolbook unrolled to 2+2 with a loop) where the upstream tree already
   contains such a sibling — the sibling is the variant and is withheld from development.
   Withholding a sibling is *not* an external test: any mechanism developed against it may
   already encode its shape. It is a weaker S2-style family holdout, and must be labelled as
   such.
3. **Compiler variation**: rebuild an upstream `.ml`-described object from its C/assembly
   source with different flags, where the source is available in the benchmark tree, with the
   resulting object's correctness established independently.

**S3 must ultimately be externally induced** (correction of record). The strongest and only
publication-grade form: an independent group generates the binaries and specifications and
discloses them only after the compiler and the permitted lemma environment are frozen. A
variant produced by the Tekmerion authors is a pre-registered internal test and is reported as
such, separately from the external result.

For each variant the frozen compiler is run; the success rate, the emitted answer identities,
the replay masks and the compiler's *unchanged* status are recorded. Any compiler edit after
freezing invalidates the run.

**Incorrect-implementation challenge set.** For a selected set of routines, produce a
semantics-*changing* variant (e.g. a flipped constant, a dropped carry step). The required
outcome is a refusal or a certified counterexample; **a timeout is not a disproof** and is
recorded as such.

## 6. Metrics and freeze point (the causal experiment, T7.8)

Arms A0–A8 as listed in `TODO.md` §T7.8. All internal arms share the candidate grammar, the
semantic machinery, the lemma library and the solver access; only the residual/trajectory/trust
mechanism differs. Budgets are fixed before the run. Reported per arm: accepted count, CPU,
wall, peak RSS, solver calls, kernel calls, certificate size, replay cost; one-time
development cost is reported separately from amortised cost.

Thresholds are frozen **before** the claim-bearing run, as recorded in `TODO.md` §T7.8.4
(≥20% relative improvement at equal compute; ≥2× compute reduction at matched coverage;
transfer advantage; zero incorrectly accepted; third-party reproduction). A run that misses a
threshold is reported as a miss.

## 7. What this file is not

It is not evidence. It contains no measured result. Its purpose is to fix the protocol before
the measurements, so that the eventual S2–S4 results cannot be shaped after the fact.
