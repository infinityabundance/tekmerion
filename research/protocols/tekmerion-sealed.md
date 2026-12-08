# Tekmerion-Sealed benchmark protocol (T11.23.10)

- **Status:** machinery and protocol only. No sealed evaluation has been run and no
  sealed result is claimed. The committed `research/axis-a/sealed-results.csv` contains
  **synthetic self-test rows only** (`synthetic=true`), not benchmark claims.
- **Harness:** `tools/sealed_bench.py` (Python standard library only).
- **Self-test corpus:** `tests/fixtures/sealed/**` (miniature synthetic targets).
- **Tests:** `tests/sealed_bench.rs` (six tests, run by `cargo test`).

## 1. Why this protocol exists

The public corpus cannot establish independent synthesis. The target proofs in
s2n-bignum have been read, and a compiler developed against them may be replaying
structure it has already seen. Re-running the same corpus, or re-running one compiler
twice, does not answer the question. What is needed is a **sealed** set:

- the machine code and the approved specification are supplied by the **evaluator**,
  not by the compiler's developer;
- the **validation proof** (the human proof, a pre-proved equivalent theorem, or a
  counterexample certificate) is supplied by the evaluator and **withheld from the
  construction engine** for the whole run;
- the engine is **frozen** before the run and is not modified per target;
- the outcome distinguishes **"the engine could not prove it"** from
  **"a counterexample was found"**.

This document fixes that protocol. It does not supply a real withheld family.

## 2. Roles and trust boundary

| Role | Supplies | Must not supply / see during construction |
|---|---|---|
| Evaluator | object bytes, approved specification, status, validation proof, digests | — |
| Freeze authority | frozen engine binary and its digest, freeze commit/tag | — |
| Construction engine | an answer or a refusal | the validation proof, upstream proof text, any pre-proved equivalent |
| Adjudicator | an independent verdict on any emitted answer | the engine's internal state |

The evaluator is **not** the compiler developer. The evaluator chooses the targets,
fixes their status, and holds the validation proofs. The developer freezes the engine
and runs it. If one party does both, the run is not an independent evaluation and must
be labelled as such.

The harness does not adjudicate answers. It records that an answer was emitted; deciding
whether the answer proves the stated theorem is a separate step (an independent kernel
run, or the evaluator's adjudicator). `proved` in the results CSV therefore means
**"the frozen engine emitted an answer"**, never "the theorem is true".

## 3. Target statuses

Each target declares one status:

- `valid` — the object implements the approved specification. The correct construction
  outcome is `proved`.
- `invalid_binary` — the specification is acceptable but the machine code is wrong
  (for example a mutated schedule, a wrong limb, or a flipped carry). The correct
  construction outcome is `refused`.
- `invalid_spec` — the machine code is acceptable but the specification is wrong
  (a weakened postcondition, a wrong modulus, or an over-constrained precondition).
  The correct construction outcome is `refused`.

The validation proof for an `invalid_*` target is a **counterexample record**, not a
proof of the stated theorem. Withholding it is still required: the engine must discover
the refusal from the object and specification, not from the evaluator's explanation.

## 4. Manifest schema

The harness reads one JSON manifest. All relative paths resolve against the manifest's
own directory.

```json
{
  "protocol": "tekmerion-sealed",
  "version": 1,
  "synthetic": false,
  "tasks": [
    {
      "task": "<arch>.<routine>.<THEOREM>",
      "arch": "arm | x86",
      "object_path": "<path>",
      "object_sha256": "<64 lowercase hex>",
      "statement_path": "<path>",
      "statement_sha256": "<64 lowercase hex>",
      "status": "valid | invalid_binary | invalid_spec",
      "validation_proof_path": "<path or null>"
    }
  ]
}
```

Rules:

- `protocol` must be `tekmerion-sealed`, `version` must be `1`.
- `synthetic` is a required boolean. If it is `true`, every task id must begin with
  `synthetic.`; if it is `false`, no task id may. This prevents synthetic self-test rows
  from ever being mixed with real evaluation rows.
- `valid` targets must name a validation proof. `invalid_*` targets may name a
  counterexample record or `null`.
- Task ids are `<arch>.<routine>.<THEOREM>`; the routine is the component immediately
  before the theorem name and names the upstream proof module `<routine>.ml`. Synthetic
  ids add a leading `synthetic.`.
- Duplicate task ids, unknown statuses, unsupported architectures and malformed ids are
  manifest errors (exit 2).

## 5. Digest discipline

Before any compiler runs, the harness recomputes the SHA-256 of every object and
specification and compares it with the manifest. **Any mismatch aborts the whole run
(exit 2).** No CSV is written and no engine is started. This makes the input identity a
precondition of the run rather than a post-hoc record.

The harness also records the SHA-256 of the validation proof (when one exists) so the
withheld artefact is identified even though it never reaches the engine.

## 6. Construction-path exclusion

Before running the engine for a target, the harness checks the construction working
directory and every declared load path. This reuses the exclusion idea of
`tools/sealed_capture.sh`.

It refuses (exit 3) if it finds:

- the **validation proof** itself, a file with the same basename, or a content-identical
  copy under another name;
- the target's **upstream proof module** `<routine>.ml`, at the top level, under
  `proofs/`, or under `<arch>/proofs/`;
- **any** `*.ml` under a directory named `proofs/` (upstream proof text).

A refusal here is a **harness** refusal, not a compiler refusal. It is reported before
the engine runs, and no CSV is written. It is never recorded as `refused` for the target,
because that would confuse "the construction path was contaminated" with "the engine
declined to prove the target".

The negative controls in `tests/sealed_bench.rs` plant a validation proof and an upstream
`.ml` in the working directory and require the harness to refuse without invoking the
engine (a run log written by the synthetic engine stays absent).

## 7. Outcomes

For each target the harness classifies the engine invocation into exactly one observed
outcome:

| observed | meaning |
|---|---|
| `proved` | exit 0 and a non-empty answer file (when the template names `{out}`) |
| `refused` | the engine's controlled refusal exit (status 1) |
| `crashed` | signal death, timeout, exit 0 without an answer, or any other exit |

The expected outcome is a function of the status: `valid → proved`, `invalid_* →
refused`. The `correct` column is `observed == expected`. An emitted answer on an
`invalid_*` target is an **incorrect acceptance** and is recorded as `correct=false`.

**Inability to prove is not a counterexample.** A `crashed` outcome is not evidence that
the target is invalid; a `refused` outcome on an `invalid_*` target is the evidence the
target is mis-specified or mis-implemented. The two categories are never merged.

## 8. Result CSV

`research/axis-a/sealed-results.csv` has these columns:

```
synthetic, task, arch, status, expected_outcome, observed_outcome, correct,
exit_code, duration_s, object_sha256, statement_sha256,
validation_proof_sha256, answer_sha256, detail
```

- `synthetic` is `true` for self-test rows and `false` for a real sealed run.
- `correct` compares the observed outcome with the status's expected outcome.
- `answer_sha256` is empty when no answer was emitted.
- `detail` records the refusal reason, the crash note, or the timeout.

## 9. Summary discipline

The harness prints a summary to standard output (it does not write a second file). The
summary reports:

- `SEALED_SUMMARY` — dataset label and task count;
- `SEALED_CATEGORY` — one line per `(synthetic, status, expected, observed)` cell;
- `SEALED_OBSERVED` — observed counts per status;
- `SEALED_CORRECT` — correct/incorrect counts per status;
- `SEALED_CSV` — the CSV path.

There is deliberately **no single accuracy across statuses**. A valid target that is
proved and an invalid target that is refused are different successes; a valid target
that crashes and an invalid target that is incorrectly proved are different failures. A
merged fraction would hide that distinction.

## 10. Running the engine

The harness invokes one command template per target, split with shell-like quoting
without a shell. The template may use `{task}`, `{arch}`, `{object}`, `{statement}`,
`{out}` and `{workdir}`. A genuine evaluation must supply a **frozen engine that reads the
supplied object and specification**; the in-repo `emit`/`emit_x86` binaries read the
benchmark tree instead, so the harness does not pretend they consume the sealed inputs.

A real run must also cap the engine. `--cap 12G` wraps each invocation in
`tools/cap.sh --timeout <secs> 12G -- <engine>`; a cap that fires is recorded as
`crashed` with `detail` naming the timeout, not retried. `tests/fixtures/sealed/` is run
without a cap because the synthetic engine allocates almost nothing.

## 11. What a genuine evaluation would need

The harness is built; a genuine evaluation is not. To run one, the following are still
required:

1. **An external supplier.** A party other than the compiler developer supplies the
   object bytes, the approved specification, the status of each target, and the
   validation proof. The supplier's identity and the transfer record are part of the
   evidence.
2. **A frozen engine that consumes the sealed inputs.** A binary tagged and pushed
   **before** the run, whose digest is recorded, which reads the supplied object and
   specification (not the benchmark tree), and which is not modified per target.
3. **Withheld proofs.** The validation proofs must exist before the run, be hashed into
   the manifest, and be kept out of the construction working directory and every load
   path for the whole run. A pre-run check that they are unreachable is mandatory.
4. **A real sealed family.** Targets not used to develop the engine, including
   deliberately wrong binaries and specifications. A family whose proofs the developer
   has already read is development data, not a sealed set.
5. **Independent adjudication.** A separate adjudicator (or kernel run) checks every
   emitted answer; `proved` from the harness is not a correctness claim.
6. **A frozen result record.** The manifest, engine digest, freeze tag, environment,
   cap, resource use and CSV are committed as a receipt; the summary keeps categories
   apart; a failure is reported, not fixed by tuning.

Until those exist, the honest state is: **the machinery is built and tested, and the
evaluation has not been run.**

## 12. Non-claims

- The committed CSV is a synthetic self-test; it is not a benchmark result.
- No real withheld family is included in this commit.
- `proved` is an emission event; it is not a theorem and not an independent acceptance.
- No number in this protocol or the harness is a claim about the frontier.

## 13. Probe-exposure disclosure and the no-probe rule (XCII.316)

**The rule, now binding.** No construction attempt may be made on a sealed target except the
registered run. "Construction attempt" means running the engine on a sealed object/specification and
using its refusal diagnostics to choose development work.

**What has already happened (disclosed).** Before this rule, the engine was run on all 12 sealed
targets three times to check dispatch and parser coverage:

- XCII.273 (`research/receipts/xcii273-sealed-object-driven-probe.md`): the ARM object-driven probe.
- XCII.274 (`research/receipts/xcii274-object-driven-x86.md`): the x86 CLI probe.
- XCII.278/279 (`xcii278-sealed-spec-shapes.md`, `xcii279-sealed-x86-shapes.md`): the parser was
  taught the postcondition shapes the targets use.

The diagnostics those probes produced are part of the disclosed exposure. They named the shapes
`divrem_const`, `muladd_const`, `div_exact`, `amont_lowdigits`, `const_pow_mod`, `linear_minus`,
`word_mod`, `pow_mod`, and the route gaps for `ksqr_16_32`, `kmul_16_32` and `montredc`. Those
shapes are general and are now part of the parser; the *routes* must not be built by iterating
against the sealed targets. The targets' upstream proof text was never opened; only the objects, the
approved specifications, and the engine's own refusals were observed.

**Why this matters.** A route built because sealed `muladd10` refused is development guided by the
test set. Such a route cannot support an independent-synthesis claim, even if it later closes the
target. The correct construction path is:

1. pick development-exposed analogues **outside** the sealed set with the same shapes
   (constant multiply-accumulate, division by a word, Montgomery reduction);
2. build and validate the general route on those analogues, including an observed strict ledger and
   a noop control that fires;
3. close the sealed target through the already-validated general route in the registered run.

**The dry-run gate.** The pilot may run only when, for each targeted stratum, an exposed analogue
has produced an observed `strict-closed` certificate in a certificate ledger **and** its noop control
has produced a `strict-failed` record (the `tools/strict_endpoint.py` control rule). A pilot run
before that gate is a guaranteed zero by construction and must not be reported as a result.

**What this does not change.** The target set, the manifest digest, the pre-registered endpoint and
the strata predictions are unchanged. This section adds a development-discipline rule and a
disclosure; it does not alter the experiment.

## 14. Upstream-proof read status and Pilot A labelling (XCII.333)

**The fact, recorded before any further claim.** During XCII.324 the x86 `madd` work read
`.bench/s2n-bignum/x86/proofs/bignum_muladd10.ml` to understand the accumulator rotation and the
carry roles; XCII.327 read it again and its backend map cites the file's block structure. Both
receipts record this. The read was of an **exposed** task, which §13 permits; it is not a sealed
probe. It nevertheless settles how the result may be labelled.

**Consequence for `arm.bignum_muladd10` (Pilot A).** The accepted `x86.bignum_muladd10` route is the
same operation as the sealed `arm.bignum_muladd10`. Its same-op sibling's human proof was read
during development. Therefore:

- the `arm.bignum_muladd10` outcome in Pilot A is **cross-ISA transfer from a route whose same-op
  sibling proof was read**. It is not blind discovery and must not be reported as one;
- the XCII.323 dry-run gate pass is a **form** pass — observed `strict-closed` records and a noop
  control that fires — on a development analogue. It does **not** satisfy the S2 stratum gate for
  the sealed operation. S2 must be passed again on a **different op** (T11.54.1.3);
- Pilot A stays "exposure-disclosed" in every table. It may report cross-ISA transfer, cost and
  assurance; it may not carry an independent-synthesis claim.

**Pilot B.** The clean experiment must use operations **disjoint from Pilot A and from every
development analogue** (including the `madd`, `muladd10`, division and Montgomery families already
touched), with the no-probe rule in force from its first commit (T11.54.5.1). Only Pilot B can
carry the blind claim.

**The three levels, stated so a table cannot blur them.**

- **L1** — the target's own proof is not read at run time. The benchmark's formal requirement;
  Tekmerion meets it for every accepted row.
- **L2** — the target's family proofs were not read during development. Pilot A does **not** meet
  this for the `muladd10` op; Pilot B is the experiment that can.
- **L3** — the invariant comes from decoded structure or discovery, not a template learned from a
  human proof. Across the two accepted loop routines the discovered column is one (madd P3), and
  XCII.289 showed it was not causally necessary there. This is the open research claim.

**What this does not change.** The 12 targets, the manifest digest, the endpoint and the strata are
unchanged. This section records a read status and a labelling rule; it does not alter the
experiment.

## 15. Physical read barrier for the registered run (XCII.352)

§13 made the no-probe rule procedural; §14 recorded the upstream-proof read status. This section
makes the barrier **physical** for the registered run.

**The rule.** The registered sealed run must execute inside `tools/sealed_readbarrier.sh`, with an
explicit allow set and deny set:

- allow (read-only): the stamped HOL tree, the capture prelude (`x25_prelude_<arch>`, `x25_defs`),
  the target object, the approved specification, and the permitted lemma scripts;
- allow (read-write): the work directory only;
- deny: every target's upstream proof file, every sealed query/proof under
  `research/sealed/queries/`, and the repository source that is not needed by the run.

The wrapper refuses to start if an allow path is inside a deny path. It runs the command under a
user-namespace mount view (`bwrap --unshare-all --die-with-parent --cap-drop ALL`): the network, PID
and IPC namespaces are dropped, the allow paths are the only ones mounted, and each deny path is
overwritten with `/dev/null` inside the view. A barrier log (JSON) is written and committed with the
run; a registered run without its barrier log is void. Since XCII.359 the wrapper **creates and
validates the log before launching the command** — if the log cannot be written or parsed the command
does not run (exit 4) — and `--registered` **requires** `TEKMERION_BWRAP_SHA256` to equal the resolved
`bwrap` digest (exit 3 otherwise, command not run). The post-run log update records the command's real
`exit_status`; a failure to record it is surfaced as a non-zero exit.

**Manifest source and network controls (XCII.361).** The sets can instead be supplied by
`--manifest <json>`: a schema-validated object (`allow`/`allow_rw`/`deny`, absolute paths, unknown
keys refused) whose bytes are hashed into the log (`manifest`, `manifest_sha256`); mixing `--manifest`
with ad-hoc `--allow`/`--deny` is refused so there is one authoritative source, and overlap is
rejected **both** ways. `--minimal-system` drops `/etc` from the system binds. The network namespace
drop is now proved by explicit negative controls: an outbound `connect` fails `ENETUNREACH` and a DNS
lookup fails, while an allowed read still succeeds (so the controls are not vacuous).

**What it does and does not do.** It enforces reachability at the process level without root. It is
not a host-level sandbox: a root process outside the namespace can still read anything. It records
the **reachable set**, not a trace of every `open`; `strace` is not installed on this host, so a
per-open access log is not available. The reachable-set log is the exposure measure the protocol can
actually produce here, and it is stronger than a prose rule.

**Verified controls (XCII.352, extended XCII.359).** `cat` of an allowed file succeeds; `cat` of a
denied file is `Permission denied`; an allow path inside a deny path exits 2; a read-write work
directory can be written and read back. XCII.359 adds: a missing `--log` exits 2; `--registered`
without the pin exits 3; a wrong pin exits 3; an uncreatable log exits 4 with the command not run;
the command's own non-zero status is passed through and recorded.

## 16. Same-operation relation for Montgomery, and the development barrier (XCII.356)

**The same-op rule, applied before any result exists.** The exposed `arm.bignum_montredc` route is
the **same operation** as the sealed `x86.bignum_montredc` (both are Montgomery reduction of a
multi-limb value). The XCII.333/§14 rule for `muladd10` applies here without modification:

- a `montredc` close on the exposed ARM routine does **not** satisfy the S3 dry-run gate for the
  sealed x86 operation; S3 must be passed on a **different op**;
- the sealed `x86.bignum_montredc` outcome in Pilot A is **cross-ISA transfer**, not discovery;
- Pilot B must not use `montredc` as a blind target. It may report the ARM close as transfer.

This is recorded now, before the route closes, so the label cannot be chosen after the fact.

**Development agents run inside the barrier too.** The muladd10 exposure happened during
development, when a worker read a sibling proof. §15's wrapper is mandatory for the registered run;
it is also required for any development session that touches a Pilot B or Go target, or the
sibling of a sealed target. The barrier log is now **mandatory** (the wrapper refuses to run
without `--log`), records the `bwrap` binary digest and the command's exit status, and a registered
run requires the pin (`--registered` + `TEKMERION_BWRAP_SHA256`, XCII.359). A development session that
cannot produce a barrier log must not be
treated as exposure-free.

**What this does not change.** The 12 targets, the manifest, the endpoint and the strata are
unchanged. This section records a labelling rule and a development-discipline rule.
