# 0043 — Isolated official-evaluator Python execution as an external judge (T11.139.14)

- **Status:** Accepted (owner ruling of 2026-12-26; narrow exception to the
  Rust-only execution policy in `AGENTS.md` §11; no coverage, reserve, kernel,
  provenance or sealed-policy verdict is changed by this record alone)
- **Date:** 2026-12-26
- **Author:** Orchestrator, recording the repository owner's ruling
- **Related:**
  - Owner ruling (2026-12-26): the frozen official evaluator may run as an
    isolated Python exception, as an external judge, not on the construction
    path; historical oracle identity is preserved.
  - Decision 0009 (`research/decisions/0009-preloaded-image-trust-fence.md`, § official evaluator is external `.bench/s2n-bignum-bench`)
  - `AGENTS.md` §11 (Python rule and sole frozen-oracle exception)
  - `research/axis-a/REPORT.md` (counter 2: documented official-evaluator `OK` runs; 278/279)

## Context

The historical official evaluator `.bench/s2n-bignum-bench` is Python-only.
The existing `AGENTS.md` §11 exception covers only frozen gate oracles named in
the frozen-oracle manifest, not the official evaluator itself, so the sanctioned
admission cycle's
`official-evaluator-ok-verdict-missing` requirement could not be satisfied
without violating the Rust-only rule. The owner has ruled that the official
evaluator may run as an isolated external judge.

## Decision

1. **One narrow exception.** Executing the unmodified frozen official evaluator
   (`.bench/s2n-bignum-bench`) on candidate answer bytes as an external judge is
   permitted solely to produce the historical official-evaluator `OK`/verdict
   receipt required by admission. It is not a general Python permission:
   Python must still never be used to run a Tekmerion script, edit a file,
   build, test, measure or verify, and no `.py` file may be edited.
2. **Not on the construction path.** The exception does not authorise Python in
   the proof-construction, emission or kernel path, in delegated subagents, or
   for any purpose other than judging a candidate answer produced by the
   autonomous engine.
3. **Identity binding and isolation.** Before running, record the sha256 of the
   evaluator entrypoint and support files
   (`assess_answer.py`, `combine-answer-and-setup.py`, `collect-problems.py`,
   `collect-verdicts.py`, `answer_csv_format.py`), the problem file and the
   candidate answer bytes. Run the evaluator read-only on a private copy in an
   isolated work directory, one candidate at a time, with no network, no writes
   to the repository, and no access to sealed answers or protected targets.
   Record the exact command, environment, exit code, verbatim stdout/stderr and
   the input/output digests in the candidate evidence. The evaluator and its
   support files must remain unmodified (digest pin).
4. **Executed by the supervising process, not a Rust-only subagent.** The
   orchestrator runs the isolated evaluator outside the delegated subagent
   sandbox after the subagent has prepared the candidate artifacts, and stores
   the receipt where the admission tool expects it. Publication and any
   repository write remain outside the sandbox as usual.
5. **Substitute evidence is not discarded.** The fresh kernel `CheckedVerdict`
   (`hyp=0`, `frees=0`, foundational mask) remains mandatory; the official
   evaluator `OK` is additional evidence, not a replacement for kernel
   validity, self-containment, dependency-closed replay or any other admission
   requirement.
6. **Fail closed.** If the evaluator cannot be run, its identity cannot be
   verified, it reports not-`OK`, or the isolated environment is unavailable,
   admission is refused and the exact blocker is recorded. No substitute claim
   or hand edit is permitted.

## Consequences

- The sanctioned admission tool can obtain the missing
  `official-evaluator-ok-verdict` receipt for kernel-checked candidates without
  weakening the Rust-only rule for construction or delegated work.
- Every evaluator run is digest-pinned, isolated, logged and reviewable.
- No coverage changes until the sanctioned transactional admission tool runs
  with every requirement satisfied.
