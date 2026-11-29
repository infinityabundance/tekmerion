# Tekmerion

A proof-verification programme aimed at beating the published frontier on measured,
externally adjudicated criteria — without overstating what has been established.

**Start here: [`research/00-VERDICT.md`](research/00-VERDICT.md).**

---

## External frontier result — Axis A (2026-11-28)

Official **s2n-bignum-bench** evaluator, v1.1 corpus (2,622 tasks; **898 functional-correctness**),
scaffold `e1c88a2`: **36/898 functional-correctness tasks = 4.009 % Pass@1, all `OK`**
(18/463 ARM = 3.888 %, 18/435 x86 = 4.138 %); the other 862 are reported as **unsupported**.
The published baselines are **0/864** functional-correctness successes for the original systems and
**five** on v1.1 (Grok 4.6).

**Scope, stated precisely:** this is the compiler's **in-sample supported surface**, not a held-out
evaluation. The official run used `TEKMERION_SIM_BACKEND=upstream` because the default tactic calls
`inference_count`, which the benchmark's HOL Light `d30e823` does not define; the bridge (including the
arithmetic certificates) is still Tekmerion's. The answers use the benchmark's own `cadical` for part
of the surface, so they are not solver-free at run time. No p384/p521 crash reproduced on this route.
**Disclosure:** the tactics for these families were designed with reference to the upstream proofs;
the emitted answers contain none of their text. **Solver split:** 0 of 36 are solver-free in this run
(the arithmetic close was not enabled at emission); the six p25519 answers with the portable backend
and the arithmetic close are the next step. Receipt `xliii-axis-a`;
`claude/tekmerion-frontier-map-2026-11.md` §Axis A.

## Axis D — native replay of the current generation (KF.00, 2026-11-29)

Fresh proof objects for the three ARM p25519 solver-free derivations are **33.8 / 6.5 / 5.4 MB**
(add/sub/neg) against IX.87's 64.9 / 90.7 / 62.4 MB, with **1.80 M / 333 k / 273 k** reachable nodes and
replay times of **1.064 / 0.257 / 0.218 s** (IX.87: 2.753 / 4.364 / 4.445 s). The inference deltas
recorded in the objects equal the strict solver-free totals (3,043,006 / 901,348 / 726,212).
**This is not a checker speed-up.** The derivations are much smaller, and almost all of the wall-clock
reduction is the smaller object; per-node throughput is 1.34–1.80× higher on these objects, which is a
locality effect, not a general implementation win. The native checker is still **not proved sound**,
and there is no independent checker comparison yet (`KF.01`). Receipt `liii`.

## Release 0.3.2 (2026-11-28) — generated arithmetic beats the expert's on `arm/sub_p25519`

Published on crates.io as `tekmerion 0.3.2`. The shipped two-sided borrow certificate
(`BRIDGE_BORROW_FLAG_TAC`, receipts `xxxix-borrow-certificate`, `xl-borrow-certificate-shipped`,
`xli-provenance`) brings `arm/sub_p25519` to **task-only 683,597** — **0.5327× the human proof** and
**0.6894× the human proof on the same engine**. This is the first shipped result where the generated
**arithmetic** is cheaper than the expert's, not the state engine carrying it.

- The characterisation costs **4,050** inferences, against **241,546** for the human `DECARRY` setup
  (**293,158** for the human block, **258,897** for the previous generated route). It uses
  `SUB_CHAIN_FLAG` / `SUB_FLAG_ARITH` as kernel lemmas, discovers the chain, weight and bound, and
  contains no Curve25519 literals.
- **Provenance, stated:** the four lemmas are **Tekmerion's own** (`tools/bridge.ml` 5160/5167/5181/
  5188), chain-length independent, and cost **7,695** inferences in the support library (**L7**), not
  in the 4,050. `task + lemma cost = 691,292` (0.5387× human) is reported as the conservative number.
  **Update (receipt `xlvii`, 2026-11-29):** the transitive static ledger shows `FLAG_LE` is *not* in the
  borrow tactic's closure and six further proof-constructing bindings *are*, so 691,292 is a
  **four-lemma charge, not a closure bound** — it over-charges one lemma and under-charges six, and the
  net sign is unknown. The task-only figure (683,597) and the four measured costs are unaffected.

### Backend modes, and what is validated

| mode | hooks | purpose | evidence |
|---|---|---|---|
| `--mode answer` | `TEKMERION_MEASURE = ref false`, counter is the constant-zero thunk | loads in the benchmark's HOL Light, which does not define `inference_count` | no `inference_count` in the emitted text |
| `--mode phase` | kernel counter | primitive-inference measurement and phase accounting | `phase_mode_is_the_normal_emitter_plus_marks`, `deinstrument ∘ instrument = id` |
| `--mode dev` | harness only | certificate/optimisation traces in a scratch process | dev scripts are never part of an answer |

The three produce the same theorem through the same tactics: the phase artefact, de-instrumented and
re-issued with the portable hooks, is **byte-identical** to the answer artefact (`tests/tools_emit.rs`,
the three-part round-trip test). What is still missing is **XLI.3.2**: running the official evaluator
with the portable backend and the arithmetic close enabled, so the submitted answers and the receipted
cost numbers come from the same tactics, and the solver-free split can be reported.
- `add` and `neg` are unchanged: 1,844,583 (0.99788×) and 688,058 (0.95369×) matched-session. Strict:
  add 3,341,180 · sub **2,180,194** · neg 2,184,655.
- **Assembly matters for strict totals (receipt `lii`).** The official **solver-free** answers for the
  three p25519 tasks load a much smaller reachable bridge: strict **add 3,043,006 · sub 901,348 ·
  neg 726,212** (`L7` 1,198,423 / 217,751 / 38,154), all `STATEMENT_OK`. The task-only numbers above do
  **not** change (`ΔTASK = 0`); the whole reduction is the support-library load. A strict figure must
  therefore name its **assembly** (phase vs solver-free), just as it names its accounting.
- Every declared lever now emits an **explicit event** (`LEVER liveness/supersede/frame/borrow/
  modular-projection …`), and a phase run fails if a required lever fires or skips without one.
- **Scope:** in-sample on one routine. `p256`, `p256k1`, `p384`, `p521`, `sm2` fall back (and
  `p384`/`p521` currently crash in the fallback — taxonomy pending). Not a strict win, not a
  wall-clock win, not a world first.

## Release 0.3.1 — `arm/sub_p25519` beaten (matched-session) (2026-11-28)

Published on crates.io as `tekmerion 0.3.1`. **`arm/sub_p25519` is now beaten as well**
(`research/receipts/xxxvii-direct-residue.md`, measured at `748232d`):

- `arm/sub_p25519` **task-only 938,444 vs the human proof's 1,283,174 (0.731346×, 344,730 fewer)**, strict
  2,435,041. Matched-session measured directly (`MATCHED_RESULT … task=938444 total=2435041`);
  `STATEMENT_OK aconv=1 hyps=0 axioms=3`; three plain runs and the phase run all 2,435,041.
- Mechanism: an **early borrow characterisation** (`carry_s8 ⇔ m < n`, proved after step 8 and
  substituted) followed by a **generic direct-residue close**. The close discovers the limb base, limb
  count, `k = 255`, the mask `2^63−1`, `δ = 19` and the residue from the goal and modulus theorem; it
  does not contain Curve25519 literals. Unsupported shapes fall back to the old route unchanged.
- `add` and `neg` are unchanged: 1,844,583 (0.99788×) and 688,058 (0.95369×) matched-session. Strict:
  add 3,341,180 · sub **2,435,041** · neg 2,184,655.

Scope and status, stated precisely:

- **The measured victory is one routine, `arm/sub_p25519`.** The recogniser handles only that mask
  layout. `p256`, `p256k1`, `p384`, `p521` and `sm2` **fall back** (and `p384`/`p521` currently crash in
  the fallback — see the failure taxonomy). They are not claimed.
- **All three wins are in-sample.** The residue recogniser, the aggregate cache, liveness and the
  selector work were all developed while looking at these same three routines. Held-out generalisation
  is `SUB.1d`, with the freeze sealed **before** the recogniser is touched. Until that runs, this is a
  method under test, not a demonstrated general method.
- **The sub margin is the state engine plus structural arithmetic superiority on the same engine.**
  Measured (`xxxviii-sub2x2`): generated **938,444** vs human **991,532** on the Tekmerion engine
  (**53,088 fewer, 0.946459×**); the state engine improves the human body by 291,642 (22.73 %). The
  early-borrow characterisation is still the human's own method applied to a smaller accumulator set,
  so this is **structural**, not yet a cheaper decision procedure. The `add`/`neg` wins remain
  state-engine-dominant (`xxxiv-2x2`).
- It is still not a strict win, a wall-clock win, or a world first, and no historical-priority claim
  is made.

**Post-0.3.1 development (now released in 0.3.2).** The two-sided borrow certificate
(`BRIDGE_BORROW_FLAG_TAC`, receipt `xl-borrow-certificate-shipped`) replaces the 241,546-inference
`DECARRY` characterisation with **4,050** inferences, bringing `arm/sub_p25519` to **task-only
683,597 (0.5327× human; 0.6894× the human proof on the same engine)**. This is the first place where
generated arithmetic is **cheaper** than the human proof's, not merely parameterised from it. See
Release 0.3.2 above. Addition and negation cannot use this certificate as emitted: add's chain is an
`ADD` pattern with a word constant and its reference close still decides the condition; neg's zero
test is an OR reduction, not a subtract-with-borrow chain. The measured per-call tables
(`xli-provenance`) retarget them: add's cost is the `DECARRY` blocks (427,124 + 307,097), neg's
characterisation is only 1,586 so its gap is in the close.

## Release 0.3.0 (2026-11-28)

Published on crates.io as `tekmerion 0.3.0`. This release records the first **measured**
matched-session victories (`research/receipts/xxxiii-win.md`, measured at `a833e2f`):

> Tekmerion automatically generated a kernel-checked proof of the ARM Curve25519 negation
> correctness theorem requiring fewer primitive HOL Light inferences than the original hand-written
> s2n-bignum reference proof, under matched-session accounting.

Measured with the shared support library kernel-checked and loaded before the counter
(`L7 = 1,496,597`) and the task proof counted alone: **neg 688,058 vs 721,473 (0.95369×, 33,415
fewer)** and **add 1,844,583 vs 1,848,494 (0.99788×, 3,911 fewer)**. Subtraction remains above the
human proof (2,641,937, 2.05891×). Strict self-contained totals including the library are add
3,341,180 · sub 4,138,534 · neg 2,184,655. It is **not** a strict win, a wall-clock win, or a world
first; the claim is matched-session on one family.

**The win requires Tekmerion's state engine.** On the *upstream* simulation backend the same
generated `neg` proof costs **740,458** (measured A/B, `AB_STRICT backend=upstream 2237055`), which is
above the human 721,473. The arithmetic route alone therefore does not beat the human proof; the
Tekmerion-owned simulation tactics (supersede, the one-shot `MAYCHANGE` frame, static liveness) carry
it under. Beating the human proof with **both** proofs on the same simulator is the next target
(arithmetic parity), and is not part of this claim.

**Measured qualification (append-only, `xxxiv-2x2`, commit `f861b7d`).** The missing cell has now
been measured. On the **same** Tekmerion simulator, Harrison's `neg` proof costs **562,053**, and the
generated proof **688,058** (**1.224×**, 126,005 more). For `add`: human **1,576,920**, generated
**1,844,583** (**1.170×**, 267,663 more). The state engine improves the human proof by 22.1 % (`neg`)
and 14.7 % (`add`). So the 0.3.0 victory is a **whole-system, state-engine-dominant** victory; the
generated arithmetic is **not yet cheaper than Harrison's**. Arithmetic parity is the next target.

Both upstream reference proofs derive from John Harrison's original work (addition `d7e20406f`,
negation `4c8f40eb9f`); the negation proof was added as “Add curve25519 field negation” on
2022-03-08 and has since been maintained upstream.

## Release 0.2.0 (2026-11-26)

Published on crates.io as `tekmerion 0.2.0`. What is actually demonstrated, and
what is not, is summarised in [`CHANGELOG.md`](CHANGELOG.md). In brief:

- **Solver-free machine-code proofs**, *opt-in and currently 3 of the 27 tasks* (the other 24
  still use the certified-SAT route): ARM Curve25519 add 5,745,767, sub 9,029,510, neg
  5,683,733 primitive inferences, against 111,523,776 / 87,971,295 / 33,910,447 on the sliced
  SAT route (19.4×, 9.7×, 6.0×) and 1,848,494 for the human `add` proof (3.1×). Zero solver
  invocations, checked with a failing `cadical` shim on `PATH`.
  *Measured at `c6f5106` (`sub`/`neg` re-run today; `add` at `81f84db`, same bridge). Totals are
  only comparable within a commit — the inlined support library grows, which shifts every answer
  by a constant.*
- **Later measurement (append-only, 2026-11-27, `cdd673f`, receipt `ix91`):** the XXIII.B1
  per-carrier aggregate premise fast path reduces the strict self-contained totals to **add
  5,268,391** (2.85× human), **sub 8,217,594** (6.40×), **neg 5,683,733** (7.88×, unchanged —
  its proof has one aggregate, so the selection is a no-op). The published crates.io 0.2.0
  artefact predates this; these are repository measurements, not a crate release.
- **First measured matched-session wins (append-only, 2026-11-28, `a833e2f`, receipt `xxxiii-win`):**
  with the shared support library kernel-checked and loaded before the counter (`L7 = 1,496,597`) and
  the task proof counted alone, the generated proof of **`arm/neg_p25519` costs 688,058 primitive
  inferences against the human proof's 721,473 (0.95369×, 33,415 fewer)**, and **`arm/add_p25519` costs
  1,844,583 against 1,848,494 (0.99788×, 3,911 fewer)**. Subtraction remains above at 2,641,937
  (2.05891×). Strict self-contained totals (including L7): **add 3,341,180 · sub 4,138,534 ·
  neg 2,184,655**, cumulative −52.76 % since IX.89. Five timed repetitions per task (counts
  bit-identical; wall medians 91.1 / 91.8 / 88.0 s). Every run `STATEMENT_OK aconv=1 hyps=0 axioms=3`,
  upstream hashes pinned and `UPSTREAM_UNCHANGED 1`, A/B identical (`states=39 assumptions=831
  frames=38 bridge_hyps=7`), plain = phase, freeze `v8` (8 `TEKMERION_*` vars) at `a833e2f`. The win
  is matched-session on one family; it is **not** a strict win, a wall-clock win, or a world first.
- **Latest measurement (append-only, 2026-11-28, `d680aaa`, receipts `ix92`–`xxxi-a-e`):** the slim
  close, the refutations, the certificates, the hoisted fact, the carry-bound certificate, the entry
  hoist, canonical-row replay, the zero selector, the supersede update, the one-shot frame and
  **static liveness** bring the strict totals to **add 3,614,049** (**1.96×** human), **sub 4,592,446**
  (**3.58×**), **neg 2,221,294** (**3.08×**). Cumulative since IX.89: add −37.1 %, sub −49.1 %,
  neg −60.9 %. Derived matched-session (L7 1,496,597): **2,117,452 (1.145×) / 3,095,849 (2.412×) /
  724,697 (1.0045×)**. **Neg's matched-session target (< 721,473) was missed by 3,224** — a
  conservative-liveness floor, recorded as a miss. Every run `STATEMENT_OK`; upstream hashes pinned
  and printed; A/B `aconv`-identity on goals, frames and bridge hypotheses. The shared s2n-bignum
  framework is untouched; all Tekmerion tactics are inlined and charged to the task.
- **Measured matched-session (append-only, 2026-11-27, `7acf887`, receipt `xxx-e`):** with the support
  library preloaded and kernel-checked before the counter (L7 = **1,496,597**), the task proofs cost
  **add 2,591,777 (1.40× human) · sub 3,472,959 (2.71×) · neg 1,351,423 (1.87×)**. `L7 + matched =
  strict` exactly on all three; every run is `STATEMENT_OK`, and a no-library control fails to build.
- **27/27 generated proofs** accepted by upstream s2n-bignum's own build, including
  upstream's `_SUBROUTINE_CORRECT` derived from ours (same contract, same names,
  whole-tree `make` green).
- **First proof-object export and independent Rust replay**: `ADD_SYM`, 227
  reachable nodes, 7,039 bytes. Provisional — the checker is well-formed, not proved
  sound.
- **Freeze `v6` sealed** (`freeze-rust-closure-v6`): source and runtime closure plus
  the bound `TEKMERION_*` configuration.

Not demonstrated, and stated as such: no native machine-code theorem yet, G1–G3
soundness obligations open, `x86/add` exhausts memory, `arm/add_p256` emits no
aggregate, and coverage is still the same 27 routines.

---

## The short version

The brief's target — beat 6.35% on `s2n-bignum-bench` — is not the frontier. The same
published abstract reports 10.26% for a five-attempt feedback loop, and all original
baselines solve **0 of 864** functional-correctness tasks. The real opening is that
category, not the aggregate. Three of the brief's "no published number" rows are already
occupied, and its 2,633-line figure does not reproduce against the current tree.

What is left, once those are removed, is a smaller and better programme:

| | Claim | Adjudicated by | Status |
|---|---|---|---|
| **C1** | Lossless **failure-side** trajectories on an industrial machine-code proof corpus | Conformance against `TacticTrace`; replay | Specified (`research/03-INSTRUMENT.md`) |
| **C2** | First replay-checked solve rate on the **functional-correctness** category | Public leaderboard, `CHEATING` check | Preregistered (`research/02-EXPERIMENTS.md`) |
| **C3** | **Typed revocation** of proof evidence, measured | Reproducible harness | Implemented; E3 is the claim-bearing experiment |
| **E4** | Goal-state forecasting (R3) from fields the harness already records | Structural distance vs observed goals | Preregistered |

C1 is the substrate: `TacticTrace` records `goal_before` and `goals_after` for successes and
explicitly writes nothing for failures. That blind spot is exactly the programme's thesis.
E4 is cheap but not free: `TacticTrace` samples at most 20 records per tactic and prefers the
shortest goals, so forecast residuals must be computed on C1's unsampled stream.

---

## Evidence revocation

Content-addressed proof evidence with **typed** automatic revocation.

The third invariant of the Tekmerion programme says a proof is revocable evidence: it names
its dependencies, and any dependency change revokes it. Implemented naively, that invariant
is useless — it revokes a theorem when a file is reformatted, and it cannot tell "the theorem
is no longer true" from "the theorem is still true but is now about different bytes".

This crate implements the three distinctions that make revocation usable.

| Edge kind | Means | Revoked by |
|---|---|---|
| `Semantic` | the dependent uses the dependency's *meaning* | a change of semantic digest only |
| `Subject` | the dependent is *about* the dependency's *bytes* | any byte change |
| `Attestation` | the dependency only *accepted* the dependent | any byte change, to `AttestationStale` |

Revocation reports a severity per affected object:

- `SemanticsChanged` — the proof must be redone;
- `SubjectChanged` — the statement is unchanged, but the proof no longer covers the shipped
  artefact;
- `AttestationStale` — the proof stands; the record of who checked it is stale, so replay is
  enough. This severity does not propagate.

A `Revocation` is the **delta of one update**, not the object's current status: an event
reports only what it made worse. `Store::status` recomputes effective severity from the
current head map over the transitive pin closure, and admission reads that. Without the
distinction, an artefact change followed by a checker rebuild would report only the
rebuild's attestation delta while the subject mismatch remained unresolved.

Keeping two digests per object — one for meaning, one for bytes — is the whole trick. It is
also what closes the gap s2n-bignum names in its own `SOUNDNESS.md`: nothing checks that a
downstream reassembly produced the bytes the proofs were about.

### What is enforced

1. Identity is **derived** from content. A caller cannot assert an object's digest.
2. Construction is monotone: a node may only pin an already-declared unit at its current
   digest, so the graph is acyclic by construction.
3. Every unrepresentable or ambiguous input is **refused**, never coerced. Refusal sites are
   tagged `R01`–`R16`.

### What it does not establish

It does not decide whether any theorem is true. Revocation is a graph property of *recorded*
dependencies; validity is decided only by a proof kernel. If a dependency is omitted from the
graph, the graph cannot revoke on it, and hashing cannot fix that. Hashing establishes
identity, never validity.

---

## Measured — model conformance, not a frontier result

These numbers show that the implementation matches its stated model. They are not evidence of
any advance: the ground truth is definitional. The claim-bearing experiment is E3, which runs
real reassembled object bytes through the same path.

Measured on 2026-11-22, Rust 1.98.0, this machine:

| Measurement | Value | How |
|---|---|---|
| Tests | 46 passing | `cargo test` |
| Refusal sites | 16 | `R01`–`R16` |
| Valid mutants | 16 (no non-compiling mutants) | `cargo run --bin mutate` |
| Mutation score | **16/16 = 1.000** | every disabled refusal is caught |
| Lifecycle fault sites | 5 | `L01`–`L05`, feature `fault-injection` |
| Lifecycle mutation score | **5/5 = 1.000** | every lifecycle control is caught |
| Synthetic corpus | 310 objects, 40 changes | `tests/semantics.rs` |
| Naive revocation | 240 objects needing reproof | untyped closure over changed digests |
| Typed revocation | 150 affected: 60 semantic, 60 subject, 30 attestation | this engine |
| Reproof work removed | **75.0%** of the naive total | arithmetic over the above |

The synthetic corpus number is a **model conformance test**, not empirical evidence: the
ground truth is definitional, so the improvement follows from the model rather than being
discovered by it. It guards the implementation against regression. The empirical version is
experiment E3 in `research/02-EXPERIMENTS.md`, which puts real object bytes from
`s2n-bignum` through the same path.

### The mutation harnesses

`cargo run --bin mutate` (source: `src/tools/mutate.rs`) implements invariant 5 — every
instrument proves its sensitivity. For each
refusal site it replaces `refuse!` with the no-op `skip_refusal!` and runs the suite. A
mutant that fails to compile is excluded from the score rather than counted as killed; a
site whose removal no test notices is reported as `SURVIVED` and the script exits non-zero.

The technique is not ours. It is published as refusal-site mutation testing
(arXiv 2608.26183, August 2026), which also reports 112 refusal sites of which 75 could be
deleted with a green suite. Cite it; do not claim it.

`cargo run --bin mutate_lifecycle` (source: `src/tools/mutate_lifecycle.rs`) covers the
lifecycle rather than the wire format. The crate has
an off-by-default `fault-injection` feature and a `fault(code)` switch driven by
`TEKMERION_FAULT`. Five guarded sites (`L01`–`L05`) disable, respectively, pin handling in
effective status, the pins comparison in `classify`, closure propagation in `status`,
attestation edges in `status`, and retention of the superseded node in `update`. The
harness runs the suite once per code and exits non-zero on any survivor.

### Wire format

```text
TEKMERION-EVIDENCE v2
node<TAB>kind<TAB>unit<TAB>semantic<TAB>bytes<TAB>pins
head<TAB>unit<TAB>hex-digest
```

A document is an **immutable node table plus a head map**. Each `node` line declares one
node and its identity is derived from content, so the line carries no digest. A unit may be
declared by several `node` lines; its `head` line names the current one. `semantic` and
`bytes` are `-` or 64 hex characters. `pins` is empty or a comma-separated list of
`m:unit@hex` (semantic), `s:unit@hex` (subject), `a:unit@hex` (attestation).

Pins must reference a `(unit, digest)` node declared earlier, and heads come after every
node, so the table is a topological order. Superseded nodes are emitted too: that is what
lets a dependent keep its stale pin and makes `parse(render(store))` succeed after any
update. Rendering emits the node table, then the head map.

---

## What is in this repository

```
README.md              this file
Cargo.toml             crate `tekmerion`, published as 0.3.1
src/                   Rust tooling: emitters, guard, freeze, proof objects; `src/native/` is the
                       independent certificate checker
src/tools/mutate.rs    refusal-site mutation harness (`--bin mutate`)
src/tools/mutate_lifecycle.rs  lifecycle fault-injection harness (`--bin mutate_lifecycle`)
tests/                 46 tests, including one per refusal site and lifecycle status tests
examples/              reassembly.rs: the gap s2n-bignum names, step by step
trace/                 failure-side extension to TacticTrace
  exptrace_failure.ml  write-through failure capture, `exptrace_guard`
  fixtures/            wrapper golden file and conformance record pairs
src/bin/patch_wrapper.rs  rewrites a generated kernel_wrapper.ml, fail-closed
src/bin/trace_conformance.rs  stock vs patched success records, field by field
tests/write_through.rs proves a failure reaches disk before any dump
tools/selftest.sh      runs every check above in one command
mutation-report.json   last measured parser mutation score
lifecycle-report.json  last measured lifecycle mutation score
research/
  TEKMERION-FRONTIER-PROMPT.md   the brief this work audits
  00-VERDICT.md        the verdict, eleven corrections, the three-claim programme
  01-PRIOR-ART.md      mechanism-by-mechanism audit with novelty classifications
  02-EXPERIMENTS.md    E1–E5: hypotheses, arms, endpoints, kill criteria
  03-INSTRUMENT.md     failure-side trace schema, hook point, conformance test
  sources.md           pinned commits, commands, fetched documents, unverified items
```

## Reproduce

```sh
bash tools/selftest.sh                     # everything below, one command
cargo test --offline                       # 46 tests
cargo test --offline --features fault-injection  # same suite, lifecycle faults armed
cargo run --offline --bin mutate            # refusal-site mutation score
cargo run --offline --bin mutate_lifecycle  # lifecycle mutation score
cargo run --offline --example reassembly   # the reassembly gap, step by step
```

The failure-trace scaffold is verified offline: the OCaml module is syntax-checked and
type-checked against stubs, the wrapper patcher is checked against a golden file, the
conformance checker is checked against matching and deliberately diverging fixtures, and a
test proves a failure record reaches disk before any dump call. It has **not** been run
inside HOL Light; that is the first CI job when the benchmark environment exists.

## Branches and releasing

- `main` — every published state. Nothing is on `main` that was not published.
- `staging` — all work. Committed and pushed continuously so nothing is lost.

Releasing: merge `staging` into `main`, tag `vX.Y.Z`, `cargo publish`, push the tag.

```sh
git checkout main && git merge --ff-only staging
cargo publish
git tag -a vX.Y.Z -m "tekmerion X.Y.Z" && git push origin main vX.Y.Z
```

## Non-claims

Nothing here is a frontier claim. It is a prior-art audit, a corrected ledger, and a
measured conformance test of one component. The programme's first claim begins at C1, and
no result is `INDEPENDENTLY_REPRODUCED` until someone outside the programme reruns the
frozen package.

## Licence

Apache-2.0 OR MIT.
