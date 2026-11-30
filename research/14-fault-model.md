# 14 — Bounded fault model for the native checker (XI.F.2)

Status: **design argument, not a proved theorem.** Version 1, registry
`research/fault-model.json`, validator `tests/fault_model.rs`. This document states
the model, not a claim of immunity.

## The claim and its status

The claim under consideration is:

> Under the declared bounded fault model, a check either yields a correct judgement
> or refuses issuance.

This is a *design argument*, not a machine-checked theorem, and not proved for
the executable. It is conditional on A2, A3 and A6 of
`research/08-TNPS-SEMANTICS.md` §11, and on the soundness theorem whose blast
lemma (A5/G1) and parser refinement (G2) remain open (§12). The registry records
each class; it does not enlarge what is proved.

## Why "correct or refusal" holds inside the model

The structural reason is narrow and checkable in the source:

1. `check` returns `Result<Theorem, Error>` (`src/native/check.rs`). Every
   detected anomaly is an `Err`, and `?` propagates it.
2. `Theorem` has private fields and a private constructor called only from
   `check` (`src/native/check.rs`). No other module can build one, so a caller
   cannot obtain a judgement except by a successful `check`.
3. Allocation failure aborts, and an internal `assert!`/`unreachable!` panics
   (A2). Neither aborts into `Ok`; both are fail-closed.
4. The bit-blaster has hard budgets (`MAX_VARS = i32::MAX`,
   `MAX_CLAUSES = 4_000_000`, `src/native/bitblast.rs`), so malformed material
   cannot request unbounded allocation without tripping a check or an abort.
5. Digests and the CNF are recomputed from bytes rather than trusted as
   declared (`src/native/cert.rs`, `src/native/mod.rs`).

Given A2 (a conforming compiler, no undefined behaviour) and A6 (the compiled
checker implements the abstract relations), an `Ok` is a judgement the checker
intended to issue, and a fault the code can see is refused. Whether the
intended judgement is *logically* correct is the soundness theorem's business,
conditional on A1–A6 and the open gaps; it is not established here.

## In scope

- **Input faults** (`input`): malformed, non-canonical, truncated, cyclic or
  inconsistent certificates. Refused with named errors R-N01–R-N52
  (`src/native/mod.rs`); `tests/native.rs` asserts concrete variants.
- **Memory faults** (`memory`): allocation failure and budget exhaustion abort;
  deeply nested terms can exhaust the stack and abort (A2).
- **Runtime/panic faults** (`toolchain`): an internal assertion or
  `unreachable!` panics; a panic is a refusal, not an acceptance.
- **Identity faults** (`toolchain`): a SHA-256 collision would break
  cross-artefact binding, not local validity (A1), because digests and the CNF
  are recomputed.
- **I/O at the checker boundary** (`io`): the checker does no I/O; short or
  corrupt reads surface as parse, length or digest errors.

The registry also declares, and honestly reports as unmodelled:

- **Transient hardware faults** (`hardware_transient`): bit flips in CPU, memory
  or storage are **not modelled**. There is no redundant execution, no ECC/RAS
  hook, and no verdict re-comparison.
- **Permanent hardware faults** (`hardware_permanent`): **not modelled**. One
  platform, no redundant hardware, no dissimilar second execution.
- **Compiler/runtime miscompilation** (`toolchain`, A2/A6): **not modelled and
  unproved**; G3 records that the executable is not connected to the abstract
  logic.
- **`sha2` correctness** (A3): **not modelled** as a detectable fault; it is a
  supply-chain assumption.
- **Concurrency** (`concurrency`): the scalar path is single-threaded and
  parallel checking paths do not exist, so the model covers nothing here and
  must not be read as covering a future parallel checker.

## Residual risk

The residual risk is stated per entry in `research/fault-model.json`; the
load-bearing points are:

- **Transient and permanent hardware faults are outside the model.** The claim
  does not apply to a bit flip that strikes a comparison, a cached value, or a
  verdict after it is emitted. Extending the model would require diverse
  redundant execution with a verdict comparison, end-to-end checksums with
  hardware error reporting, or a trusted execution environment. None is present.
  The fault-injection campaign IX.28 is partial and covers software guards, not
  hardware transients.
- **The executable is not refined to the logic (G3).** Compiler correctness, the
  allocator, `sha2` and the `Theorem` privacy boundary are not kernel theorems.
- **Fail-closed can be a denial of service.** Allocation failure, stack
  exhaustion and panics refuse the input and consume the process. Availability
  is not part of the claim.
- **Parser refinement (G2) is unproved.** Fuzzing and tamper fixtures are
  evidence of behaviour, not a proof that every non-grammar string is refused.
- **A caller can void the guarantee.** Catching an unwinding panic and treating
  it as success, or accepting a verdict after the checker returns, is outside the
  library's control. The library does not do either.

Within the declared model the claim is a design argument for correct judgement
or refusal; outside it there is no claim.
