# 16 — DSFB frontier position, December 2026 (T11.40.13.1–.2)

**Scope.** This file states where the programme stands against the frontier, no stronger than the
measured record. It separates capabilities, keeps the five scoreboards apart (T11.36.2), gives the
honest verdict, names one protocol an external team could challenge, and records the `madd`
contamination note. It claims **no** experimental advantage and **no** move toward industrial
autonomous proof synthesis.

---

## Superseding update — 2026-12-07

This section supersedes the live numbers below; the December snapshot is retained unchanged for the
record. Every figure here is receipted.

- **Coverage: 254 / 898** (`official_accepted: 254`, `unsupported: 643`, `superseded: 1`, 0 recorded
  failures) — `research/axis-a/coverage-summary.json`.
- **Dependency-closed: 254 / 254** in the genuine pinned session, axiom mask `{1,2,3}`, 0 hypotheses,
  0 free variables — `research/receipts/xcii25-dependency-closed-replay.json`, XCII.255.
- **`arm.bignum_madd` is closed** by the official judge (`judge: OK`, `PROFILE … 4.763 OK`, units
  seconds), re-emitted and re-judged, with P3 discovered and the zero-trip strict flag under a
  firing noop control. It is an **Official-track retrospective with mixed construction**, contaminated
  by Harrison's `W*C` term — **not** Sealed-track and **not** independent-synthesis evidence.
- **Sealed pilot:** 12/12 formal queries extracted (`research/sealed/queries`, XCII.256). The
  object-driven ARM and x86 CLIs no longer require `--task` (XCII.272/274). All 12 targets now refuse
  at the **spec/route** stage with named mathematical gaps (XCII.278/279), not at dispatch. **No
  sealed run has been executed.**
- **DSFB causal advantage remains not established.** The matched `madd` P3 ablation (XCII.289)
  closed in **both** arms; withholding the discovered ledger and emitting the template chain still
  closes the theorem (`THM_HYPS 0`), so the discovered P3 ledger is not causally necessary for that
  close. This is a negative result, recorded as an `ablation` field in
  `research/axis-a/madd-obligations.json`.
- **Cost:** the matched-engine `madd` figure for the **current reduced default** is **2.1896× the human
  proof's** primitive inferences (3,373,698 vs **7,386,915**; excess 4,013,217) — a loss, the first
  loop-proof comparison. The historical full-bridge artifact (7,318,388, 2.169×) is superseded. The
  strict-variant profile (XCII.315) is inference-identical to the default, so **failed `TRY` branches
  do not explain the excess**; it is concentrated in the composition rules
  (`REFL`/`EQ_MP`/`INST`/`TRANS`/`MK_COMB`/`BETA`), consistent with symbolic re-derivation rather
  than context size alone (`ASSUME` is flat). Receipts `xcii281`, `xcii315`.
- **Executable assurance: partial.** A first-class certificate ledger and a ledger-driven strict
  endpoint counter exist (XCII.280/287); the Rust checker refinement remains open (T11.49.8.1).
- **Dependency-addressed assembly is now the default.** 141 of the 210 generated accepted answers
  reference no `bridge.ml` binding (including route support); they now inline no bridge at all, and
  the reduced answers are **141/141 judge-attested `OK`** (XCII.302 + XCII.305), with aggregate size
  72,418,576 B → 27,353,296 B. The 25 NonEmpty and 44 solver-assisted answers are byte-identical to
  before; the 25 are themselves solver-assisted (their kept set reaches `BRIDGE_FINISH_KEEP_TAC` →
  `CSAT_TAC`) and were re-judged **25/25 `OK`** (XCII.312); the remaining 22 solver-assisted fallbacks
  were judged **22/22 `OK`** (XCII.313), so **all 210 generated current-default artifacts carry a
  judge `OK`**. This changes artifacts, not coverage (254/898); receipts `xcii295`, `xcii297`,
  `xcii299`, `xcii300`, `xcii302`, `xcii303`, `xcii304`, `xcii305`, `xcii312`, `xcii313`.

---

## 1. Capability matrix

Every row is marked **measured** or **not measured**. “Measured” means a committed receipt shows the
capability on the stated scope; it is not a claim of generality.

| Capability | Status | Evidence and scope |
|---|---|---|
| Arithmetic structure compilation | **measured** | Lifted machine-code arithmetic is compiled into residual, monomial and partial-product structure on the exercised routines; canonical-residue and column-reduction probes are in the register (`research/04-NOVELTY-REGISTER.md` Table C, W1/W5). Scoped to routines actually exercised, not a general capability result. |
| Reusable mathematical foundations | **measured** | The shared lemma library is reused across proofs; the standing decision is that the existing **43** lemmas must be applied to the live residual before another is added (`TODO.md` T11.40.15.2). The count is a repository fact, not a coverage result. |
| Memory-semantic certification | **measured** | Ghost capture and state-frame certificates for the store/destination/pointwise cases: `research/receipts/xcii170-mem-update.md`, `xcii171-store-frame.md`, `xcii172-dest-frame.md`, `xcii173-pointwise-frame.md`. Scoped to the memory-update path exercised. |
| Kernel integration | **measured** | Sealed capture invokes the pinned HOL Light kernel; **253/253** accepted answers replay dependency-closed with axiom mask `{ETA_AX, SELECT_AX, INFINITY_AX}` and zero hypotheses (`research/receipts/xcii25-dependency-closed-replay.json`). |
| Certified theorem application | **measured, incomplete** | The `madd` close does **not** complete: the sealed capture stays `Residual` at **5 subgoals** (XCII.179); 3 of the 5 were discharged and **2 remain** — the outer exit and the inner-rule bundle (`research/receipts/xcii150-madd-discharge.md`). No evaluator `OK`; both `madd` rows stay `superseded`. |
| Autonomous DSFB discovery | **not measured** | The discovery engine returns a `Candidate` or an `Obstruction`; it does not autonomously close the kernel goal. `madd` returns `I = Z + W*C − S` as a probe, not a kernel result (XCII.179–187). No run demonstrates discovery without a supplied structure or a known answer. |
| Independent unseen-code synthesis | **not measured** | No withholding run exists: `independently_constructed` is **yes = 0, no = 44, unknown = 209** over the 253 accepted rows (`research/axis-a/evidence-dimensions.csv`; `research/protocols/withholding.json` is `defined-no-runs`). |
| DSFB comparative advantage | **not measured** | No causal or frontier arm has been run (`TODO.md` T11.11 all open; T11.36.2). The only cost evidence is in-sample and same-engine on three ARM Curve25519 routines (add 0.4698×, sub 0.6894×, neg 1.2242× — a loss). |

---

## 2. Five scoreboards — kept separate (T11.36.2)

These are **five different properties**. None implies another; they must never be summed, averaged,
or reported as one headline.

| # | Scoreboard | Status | Primary evidence |
|---|---|---|---|
| 1 | Retrospective coverage | **measured: 253 / 898** (643 unsupported, 0 official failures) | `research/axis-a/coverage-summary.json` → `official_accepted: 253`, `total: 898`, `unsupported: 643`, `official_failure: 0`; per-arch arm 119/463, x86 134/435. |
| 2 | Independent synthesis | **not established** (yes = 0, no = 44, unknown = 209) | `research/axis-a/evidence-dimensions.csv`; `research/protocols/withholding.json` → `defined-no-runs`. |
| 3 | Unseen-code generalisation | **not established** (no sealed run at any tier beyond S1) | `research/protocols/tekmerion-sealed.md` §Status; `research/axis-a/sealed-results.csv` all `synthetic=true`; `TODO.md` T11.23.10. |
| 4 | DSFB causal advantage | **not established** (no causal experiment run) | `TODO.md` T11.11 (all arms open); `research/CLAIMS.md` claim (v). |
| 5 | Executable assurance | **partial** | Memory-semantic certificates exist for the exercised path (§1); the full `madd` close is incomplete (2 of 5 subgoals remain). |

**Coverage stays 253/898** until an official-evaluator `OK` **and** an independent admission. A
coverage number is never evidence for dependency closure, independence, generalisation, causality or
assurance (`research/CLAIMS.md`, Rule at line 16).

---

## 3. Honest verdict

- **Arithmetic structure and reusable mathematics are strong.** The engine compiles lifted
  machine-code arithmetic and reuses a real lemma library; these are measured capabilities.
- **Certified theorem application is incomplete.** The `madd` close begins from 5 residual subgoals
  and does not finish (2 remain); no `madd` answer secures an evaluator `OK`.
- **Autonomous discovery is not demonstrated.** The discovery engine proposes a `Candidate`; it does
  not autonomously produce a kernel-accepted proof. `madd` is additionally contaminated (§5).
- **Independent unseen-code synthesis is outstanding.** Zero answers are established as
  independently constructed, and no sealed family has been run.

**The programme has not moved materially closer to industrial autonomous proof synthesis.** What it
has is a mechanism under construction, measured on a visible corpus, with an honest incomplete close.
Any statement that reads this as a frontier or industrial result is unsupported.

---

## 4. The next result an external team could challenge (a protocol, not a result)

This is written as a **protocol** deliberately. It is not a claim that the result exists.

> **Challenge protocol.** An external team supplies an **unseen routine and its specification**,
> with the reference proof **withheld**. Before the run, the construction engine is frozen by tag and
> digest, and the **cost metric and budget are declared in advance**. The engine then attempts
> **autonomous construction** — no target-specific hand edit, no human intervention after the freeze.
> The outcome is reported per target as `proved` / `refused` / `crashed`, distinguishing “cannot
> prove” from “counterexample found”. A **lower certified cost** must be shown under the declared
> metric at the matched budget, and any emitted answer must be **independently adjudicated** by the
> supplied proof or an independent checker. A refusal or a crash is a published result, not a
> hidden failure. The target family, the withholding hash, the freeze digest and the cost definition
> are all fixed before the first run.

Until that protocol is executed and adjudicated, the named next result is **outstanding**, not
achieved.

---

## 5. Contamination note (`madd` is not blind-discovery evidence)

The discovered correction `W*C` equals Harrison's hand-written expression. In the pinned upstream
corpus:

```
.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128
  2 EXP (64 * k) * (2 EXP 64 * val(read X7 s) + val(read X6 s))
```

(the x86 proof carries the same expression with `R14`/`R13` at
`.bench/s2n-bignum-bench/s2n-bignum/x86/proofs/bignum_madd.ml:147`). Because the answer was already
present in the trusted corpus, `madd` **validates the mechanism** — that the residual path can
recover a known invariant — but it is **not evidence of blind discovery**. No novelty or autonomy
claim may rest on `madd` without this note.

---

## 6. What would change this file

- A completed `madd` close (0 residual subgoals) **and** an evaluator `OK` with independent admission
  would move scoreboard 5 from partial.
- A verified withholding run would move scoreboard 2.
- A frozen, sealed family would move scoreboard 3.
- A preregistered matched-budget causal experiment would move scoreboard 4.
- Coverage would move scoreboard 1 only at 898/898 under one frozen compiler.

Each move requires its own receipt. None may be inferred from another.
