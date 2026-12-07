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

## 5a. Primary endpoint (pre-registered 2026-12-06)

Before any sealed run, this pilot fixes a primary endpoint that can show success
**short of closure**. The secondary endpoint of §5 remains the whole-target
outcome (`proved` / `refused` / `crashed`); the primary endpoint is
`strict_certified_invariant_count`, measured per target. For each target it
counts the invariant subproofs that pass under the strict flags
`TEKMERION_STRICT_P3`, `TEKMERION_STRICT_ACC` and `TEKMERION_STRICT_ZT` while a
positive control FIRES (`TacticFailed`, or `Failure("NO_TAC")`), and sums those
strictly certified invariants over the 12 frozen targets. The machine-readable
record is `research/sealed/endpoint.json`.

A 0/12 result alone cannot distinguish a working engine from a broken one. The
pre-registered strata (`research/sealed/STRATA.md`) predict zero `Close`
outcomes, so a run in which every target returns `Refused` or `Residual` is the
expected baseline and carries no information about whether the mechanism ran at
all. The primary endpoint makes the pilot informative below closure: an invariant
subproof that the kernel accepts under the strict flags, and that the no-engine
baseline does not certify, is evidence that the engine did work even when no
target closes.

The **baseline arm** is the same engine and the same budget
(`budget_equals_primary: true`) with `TEKMERION_DSFB_BASELINE` set. That flag
currently gates only the shift-discovery path (`src/tools/emit.rs`, around line
10611). Where a target invokes no discovery path, the baseline is the same
capture with the certificate withheld; this is reported per target and is not
treated as a discovery-path zero. The **success criterion** is: *at least one
target yields a strictly certified invariant that its baseline arm does not.*
If no target clears that bar, the pilot has found no evidence the mechanism
works and says so; the target set is not changed to manufacture a success.

## 6. What the protocol requires before any claim

For a sealed result to count as evidence for scoreboard 2 or 3 (independent
synthesis / unseen-code generalisation), **all** of the following must hold:

1. the family was sealed under §3 before any read of its human proof;
2. the freeze digest of §2 was published before the first run;
3. the outcome is `proved` under §5, independently adjudicated;
4. the cost is reported under the frozen metric at the declared budget, and it is
   compared only against a baseline run on the same frozen compiler;
5. the access log shows the human proof was never read.

A pilot result must report the primary endpoint of §5a — the strict certified
invariant count against its baseline arm — alongside the `proved` / `refused` /
`crashed` outcome of §5, because the outcome alone cannot separate a working
engine from a broken one on a target set predicted to close nowhere.

Absent any one of these, the result is an official-track observation and is
labelled as such. It does not move a scoreboard.

## 7. Why `madd` cannot be the pilot

`madd` was the first development instance of residual-directed inverse
telescoping, and its discovered `W*C` equals the hand-written term at
`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`. It is an
engineering validation of the mechanism, not a sealed target. It is reported in
this artefact only as the visible, contaminated case; the sealed pilot is a
separate, not-yet-run experiment.

---

## Sealed target list (committed 2026-12-06)

This section is normative. It binds the 12 targets selected by XCII.218
(T11.42.3) to this protocol. The selection record is
`research/sealed/SELECTION.md`; the machine-readable manifest is
`research/sealed/targets.json`, produced deterministically by
`tools/select_sealed_targets.py`.

**Manifest SHA-256:**
`4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`

Selection rule: `status != "official_accepted"`, `op` outside the
receipt-derived touched set, and a local object under
`.bench/s2n-bignum/<arch>/`. The pilot uses 6 ARM + 6 x86, 11 distinct ops, and
no two targets share an `(op, family)` pair. `madd` is in the touched set and is
not eligible.

| task | arch | op | family | object | spec |
|---|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | arm | `amontredc` | — | `.bench/s2n-bignum/arm/generic/bignum_amontredc.o` | `.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | arm | `cdiv` | `exact` | `.bench/s2n-bignum/arm/generic/bignum_cdiv_exact.o` | `.bench/s2n-bignum/arm/proofs/bignum_cdiv_exact.ml` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | arm | `divmod10` | — | `.bench/s2n-bignum/arm/generic/bignum_divmod10.o` | `.bench/s2n-bignum/arm/proofs/bignum_divmod10.ml` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | arm | `ksqr` | `16_32` | `.bench/s2n-bignum/arm/fastmul/bignum_ksqr_16_32.o` | `.bench/s2n-bignum/arm/proofs/bignum_ksqr_16_32.ml` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | arm | `montifier` | — | `.bench/s2n-bignum/arm/generic/bignum_montifier.o` | `.bench/s2n-bignum/arm/proofs/bignum_montifier.ml` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | arm | `muladd10` | — | `.bench/s2n-bignum/arm/generic/bignum_muladd10.o` | `.bench/s2n-bignum/arm/proofs/bignum_muladd10.ml` |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | x86 | `cdiv` | — | `.bench/s2n-bignum/x86/generic/bignum_cdiv.o` | `.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | x86 | `cmnegadd` | — | `.bench/s2n-bignum/x86/generic/bignum_cmnegadd.o` | `.bench/s2n-bignum/x86/proofs/bignum_cmnegadd.ml` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | x86 | `cmod` | — | `.bench/s2n-bignum/x86/generic/bignum_cmod.o` | `.bench/s2n-bignum/x86/proofs/bignum_cmod.ml` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | x86 | `kmul` | `16_32` | `.bench/s2n-bignum/x86/fastmul/bignum_kmul_16_32.o` | `.bench/s2n-bignum/x86/proofs/bignum_kmul_16_32.ml` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | x86 | `modexp` | — | `.bench/s2n-bignum/x86/generic/bignum_modexp.o` | `.bench/s2n-bignum/x86/proofs/bignum_modexp.ml` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | x86 | `montredc` | — | `.bench/s2n-bignum/x86/generic/bignum_montredc.o` | `.bench/s2n-bignum/x86/proofs/bignum_montredc.ml` |

The object and spec SHA-256 digests are recorded per target in
`research/sealed/targets.json`; the manifest hash above commits to them.

### Freeze rule (normative)

1. **After the manifest hash is committed, no hand work on a sealed target.**
   The operator may not edit, nudge, seed, witness, or special-case any of the
   12 targets or their emitted tactics. A hand edit, a hand-supplied witness,
   or a target-specific special case **voids the run**; the void is published,
   not hidden.
2. **The hash is the freeze point.** The target list is not edited in place.
   Adding, removing, or replacing a target is a new manifest hash and a new run;
   it is not a modification of this run. Rebuilding the selector output must
   reproduce the hash byte for byte.
3. **The operator attests the sealing condition.** Local evidence cannot prove
   that nobody has read these routines. Before the first run the operator
   attests that no team member has read the human proof of any selected target
   or its `(op, family)`, as required by §3. The attestation is recorded with
   the run.
4. **The 253 retrospective answers are not sealable.** They were built with the
   human proofs visible. Only routines outside them can supply an independent
   result. This list is drawn from that outside set.

---

## Sealed engine freeze and query separation (committed 2026-12-06)

This section is normative. It binds the engine freeze
(`research/sealed/frozen.json`), the query separation
(`research/sealed/queries.json`), and the withholding guard
(`tools/sealed_guard.sh`) to the sealed pilot. It implements T11.43.7.

### Engine freeze

`tools/freeze_sealed_engine.py` records, deterministically and without a
timestamp, SHA-256 and byte length for:

* the engine binaries `target/release/emit` and `target/release/emit_x86`,
  falling back to `target/debug/` when release is absent and recording the
  profile used;
* `Cargo.lock` and every declared package in its closure (name and version);
* the kernel library scripts `tools/madd_prelude_check.ml`,
  `tools/mul_forms_check.ml`, and `tools/telescope_check.ml`;
* the stamped HOL image entry point `.bench/hol-light-stamp3/hol.sh`, the
  library `hol_lib.cmxa`, and the capture prelude/defs
  `.bench/xcii34/gen/x25_prelude_*` and `x25_defs.*`;
* the Rust compiler version and the OCaml compiler version taken from the
  stamp.

The recorded manifest digest is `4437f90f…`. Two runs of the freezer are
byte-identical.

### Query separation

`tools/extract_sealed_queries.py` records, for each of the 12 targets, whether a
query was already retrieved by the benchmark at `.bench/*/<task>/query.txt`.

* A retrieved query is copied to `research/sealed/queries/<task>.txt`, hashed,
  and recorded with `status: extracted`.
* An unretrieved query is recorded with `status: absent` and the reason
  `not retrieved locally; requires the benchmark retrieval step, not the
  upstream .ml`.

**The query is never taken from the proof.** The upstream `.ml` is not opened,
parsed, or reconstructed from; absence stays absence.

### Withholding guard

`tools/sealed_guard.sh` takes a task id and a command's inputs and refuses
(non-zero) when:

1. the object is not a `.o` — in particular, when it is a `.ml`;
2. a `--lemmas`/`--prelude` argument names an upstream proof file, a file under
   a `proofs/` directory, or a file whose name matches the target's routine;
3. a `--query` path is outside `research/sealed/queries/` (and is not an
   explicit `--allow-query` path), or is an upstream `.ml`.

It prints one line, `sealed_guard: task=<id> verdict=<allow|refuse>
reason=<text>`, and records egress as `unverified` because it cannot enforce it.
`--self-test` checks an object (allow), a `.ml` object (refuse), and a proof in
`--lemmas` (refuse).

### Void-run rule (normative)

**A run whose inputs are not covered by `frozen.json` is void.** Concretely:

1. The engine binaries, `Cargo.lock` and its dependency closure, the kernel
   library scripts, and the HOL image/prelude used by a run must all match the
   digests in `frozen.json`; a mismatch voids the run.
2. A query used by a run must be one recorded in `queries.json`; a run may not
   substitute a query reconstructed from the proof.
3. Every run invokes `tools/sealed_guard.sh` first; a `verdict=refuse` voids the
   run. The guard's lexical checks bound what it can prove; egress remains
   `unverified` and is reported as such.
4. A void is published, not hidden, exactly as §1 requires.
