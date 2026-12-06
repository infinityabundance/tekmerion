# PROTOCOL — the sealed pilot (T11.40.9.2)

**Status: this is a protocol, not a result.** No sealed pilot has been run for any
family other than `madd`, and `madd` is contaminated (see `CLAIMS.md` §5). Nothing
in this file asserts that a withholding experiment happened. It defines the terms
under which one would be admissible, so that the terms are fixed before anyone
runs it.

This file is separate from `CLAIMS.md` on purpose: a protocol can be written and
criticised without any claim that it was executed. `research/16-DSFB-FRONTIER-2026-12.md`
§4 states the same challenge protocol in one paragraph; this file expands it into
the operational rules a sealed pilot would have to satisfy.

---

## 1. The two tracks

| track | published? | human proofs | access | what it can support |
|---|---|---|---|---|
| **official track** | yes | readable | open repository, any time | retrospective coverage (scoreboard 1), replay, comparison on known code |
| **sealed track** | no | withheld | audited, one-way, egress off | independent synthesis (scoreboard 2), unseen-code generalisation (scoreboard 3) |

The official track is what `results/coverage.md` reports (253/898). It cannot
support an independence claim: the human proof, the target and the engine share a
readable corpus, so an answer may be reconstructed from the answer. The sealed
track exists to remove that path. The two tracks never share a run.

## 2. What is frozen before the first run

Every one of these is fixed and digested **before** the engine sees the sealed
target:

1. **Compiler and engine.** The Rust compiler version, the `tekmerion` executable,
   and the HOL Light kernel tree are pinned by tag **and** SHA-256. The freeze
   digest is published before the run. Rebuilding during a run voids the run.
2. **Logical environment.** The prelude and the library lemma files are hashed in
   load order (`tools/capture_emitted.sh` already records this as
   `manifest=library … hashed=6`, `manifest=kernel … hashed=4`,
   `manifest=execution … hashed=13 unhashed=3`; see `SOUNDNESS.md`).
3. **Budgets and metric.** The step budget and wall/memory budget are declared in
   advance, and the cost metric is the integer `Cost(Π)` of
   `src/tools/cost.rs` (XCII.186) with its weights fixed in the protocol. The
   metric is a chosen ordering, not a universal truth; it is fixed so it cannot
   be chosen after the result is seen.
4. **The target list.** The exact task ids, architectures, object files and query
   files are listed and hashed. A target added after the freeze is a new run.
5. **The adjudicator.** The independent checker (the supplied human proof or an
   independent checker) and its version are fixed.

## 3. What is withheld

- The **human proof** of every target in the sealed family is removed from the
  engine's read path and from every network-accessible location before the freeze.
- The **target family** is a family whose human proof the engine has never read.
  This is the rule that makes the pilot sealed:

  > **Sealing rule (normative).** The pilot is sealed **before** anyone on the
  > team reads a non-`madd` family's human proof. Once a human proof of a family
  > has been read by any team member or supplied to the engine, that family can
  > only serve as an official-track target. It may not be the sealed target, and
  > no result on it may be reported as independent.

  This rule is stated first because it is easy to violate by accident: a single
  read of the withheld proof — by the operator, by a model, by a tool that logs
  it — contaminates the family exactly as `madd` is contaminated. The rule is
  therefore checked at the start of the run, not at the end.

- The engine receives only the **routine, the specification, and the decoded
  transitions** the official path already allows; it does not receive the human
  proof, the answer tactic, or any hint derived from them.

## 4. Audited access and egress

- The sealed run executes with **egress off** (no network) and with the human-proof
  paths unmounted or permission-denied, not merely "not referenced".
- Access is **audited**: the run records which files were opened, by which
  process, and the human-proof paths are asserted to be absent from that log.
- No human intervention is permitted after the freeze. A hand edit to the emitted
  tactic, a hand-supplied witness, or a target-specific special case voids the
  run; the void is published, not hidden.
- The operator may not read the withheld proof during the run. If the operator
  must inspect the target to set up the harness, that inspection is logged and
  limited to the interface the engine already gets.

## 5. Outcomes, reported per target

Each target is reported as exactly one of:

- `proved` — the engine emitted a tactic and the sealed kernel accepted it with
  the axiom mask `{ETA_AX, SELECT_AX, INFINITY_AX}` and zero hypotheses, and the
  independent adjudicator accepted it;
- `refused` — the engine returned `Obstruction` / `Unsupported` /
  `BudgetExhausted` and did not claim a proof;
- `crashed` — the process failed, timed out, or was capped.

A refusal or a crash is a **published result**, not a hidden failure. A run whose
tactic reaches the kernel but leaves residual subgoals (as `madd` does at 5) is
`refused`, not `proved`.

## 6. What the protocol requires before any claim

For a sealed result to count as evidence for scoreboard 2 or 3 (independent
synthesis / unseen-code generalisation), **all** of the following must hold:

1. the family was sealed under §3 before any read of its human proof;
2. the freeze digest of §2 was published before the first run;
3. the outcome is `proved` under §5, independently adjudicated;
4. the cost is reported under the frozen metric at the declared budget, and it is
   compared only against a baseline run on the same frozen compiler;
5. the access log shows the human proof was never read.

Absent any one of these, the result is an official-track observation and is
labelled as such. It does not move a scoreboard.

## 7. Why `madd` cannot be the pilot

`madd` was the first development instance of residual-directed inverse
telescoping, and its discovered `W*C` equals the hand-written term at
`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`. It is an
engineering validation of the mechanism, not a sealed target. It is reported in
this artefact only as the visible, contaminated case; the sealed pilot is a
separate, not-yet-run experiment.
