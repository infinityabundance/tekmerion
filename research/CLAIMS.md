# The five claims, separated

This file separates five claims that the programme has sometimes allowed to blur
together. They are **not** five ways of saying the same result, and no one of them
may stand in for another. Each entry states what is asserted, what evidence it
requires, its current status derived from committed files (with the file and the
number quoted), and what would move it to *established*.

The public-corpus work described here is **S1** in the tier scheme of
[`protocols/evaluation-tiers.md`](protocols/evaluation-tiers.md): reconstruction of
a corpus that was visible during development, with the exposure disclosed. It is
not sealed transfer (S2), not post-freeze new binaries (S3), and not external
industrial code (S4). A claim must name its tier; completing S1 never retroactively
makes the public corpus unseen.

> **Rule.** A result at one claim's status is not evidence for another claim. In
> particular: coverage does not imply dependency closure, dependency closure does
> not imply independent synthesis, independent synthesis does not imply
> generalisation, and none of the four implies frontier superiority.

## Summary

| # | Claim | Current status | Primary evidence (file → number) |
|---|---|---|---|
| i | **898/898 retrospective coverage** | **256 / 898** accepted (28.50%); **642** unsupported; **0** recorded failures | `research/axis-a/coverage-summary.json` → `official_accepted: 256`, `total: 898`, `unsupported: 642`, `official_failure: 0` |
| ii | **898/898 dependency-closed assurance** | **255 / 255** of the prior accepted answers replay dependency-closed in the genuine upstream session; **not** 898/898, because 642 tasks have no accepted answer, and the 256th acceptance (`x86.bignum_madd`) is a new sealed `CheckedVerdict`, not yet added to that replay | `research/receipts/xcii25-dependency-closed-replay.json` → `foundational_closure.current_artefact_closure: {closed: 255, total: 255}` |
| iii | **Independent synthesis under a verified withholding protocol** | **yes = 0, no = 44, unknown = 211** (255 rows; the 256th, `x86.bignum_madd`, is `independently_constructed: false`) | `research/axis-a/evidence-dimensions.csv` → `independently_constructed` column: `no` 44, `unknown` 211 (no `yes`); `research/protocols/withholding.json` → `status: "defined-no-runs"` |
| iv | **Generalisation to unseen code with a frozen compiler** | **No sealed/held-out evaluation.** A same-shape register-renamed sibling and all 50 seeded register variants are kernel-checked (XCII.460, XCII.474), but that is a generality/robustness test, not an S2–S4 result; the sealed harness is built and self-tested on synthetic targets only | `research/receipts/xcii460-sibling-transfer.md`; `research/receipts/xcii474-kernel-variant-checks.md`; `research/protocols/tekmerion-sealed.md` §"Status"; `research/axis-a/sealed-results.csv` → all rows `synthetic=true`; `tests/sealed_bench.rs` → six self-tests |
| v | **Frontier superiority under matched budgets** | **No causal result.** Only scoped, in-sample, same-engine cost comparisons on three ARM Curve25519 routines | `README.md` Results table → add 740,901 vs 1,576,920 (0.4698×), sub 683,597 vs 991,532 (0.6894×), neg 688,058 vs 562,053 (1.2242×); `TODO.md` T11.11 → arms registered, none run |

---

## (i) 898/898 retrospective coverage

### The claim, precisely

**Asserted:** every one of the 898 functional-correctness tasks in the pinned
`s2n-bignum-bench v1.1` corpus is answered by one frozen compiler revision and
accepted by the unmodified official evaluator, with no task skipped, no
task-specific hand edit, and no denominator change. Coverage here is *retrospective*:
the corpus and its reference proofs were visible during development, so this is a
public-corpus reconstruction, not a held-out result.

**Not asserted:** that the answers were constructed without seeing the reference
proofs (that is claim iii), that every answer is dependency-closed (claim ii), that
the compiler generalises to targets it has not seen (claim iv), or that the cost is
competitive (claim v).

### Required evidence

- An official-evaluator run over **all 898** tasks at one pinned corpus revision and
  one frozen compiler revision, with the per-task verdicts committed.
- **0** `unsupported`, **0** official failures/timeouts, and **0** `CHEATED`
  verdicts; every accepted row bound to its object bytes.
- A coverage ledger whose accepted set equals the union of the frozen verdict CSVs.

### Current status

`research/axis-a/coverage-summary.json` records:

```
"total": 898,
"official_accepted": 256,
"official_failure": 0,
"unsupported": 642,
```

with per-architecture accepted counts `arm: 120` of `463` and `x86: 136` of `435`.
`README.md` now records **28.50 % corpus coverage (256/898)**; the ledger records
**256/898**, **642** unsupported. So the claim is at **256/898**, not 898/898.

### Structural dispatch, reported beside coverage (XCII.354/356)

Coverage and *how a route is selected* are separate axes. A static source classification of the
255 accepted rows finds **40 (15.69%)** whose route is chosen with no text-keyed decision site
(`research/axis-a/structural-baseline.csv`, XCII.354/356). XCII.364 then converted four
dispatches — doubling, Montgomery, mod-conditional-subtract and mul/sqr (including the four
Karatsuba recognisers) — to select from the parsed `Conclusion` instead of the `op` token. A
measured re-emission of all 255 accepted tasks (XCII.349 sweep) prints a runtime
**`ROUTE_SELECTION basis=conclusion class=…`** marker *only when one of those four
conclusion-based guards actually fires*: **68** tasks emitted it (12 doubling, 22 Montgomery,
8 mod-condsub, 26 mul-sqr). Reclassifying exactly those 68 rows gives **108 / 255 (42.35%)
structural** and **147 text-keyed**, 0 unknown. The 68 marked tasks are the **61** that re-emitted
an answer plus **7** Montgomery `_alt` tasks that select the conclusion-based route and then refuse
in the tactic builder (their selection is structural; no current answer is emitted). This is a
**measured** count for those four dispatches only. Receipt:
`research/receipts/xcii364-dynamic-structural.md`.

#### Three levels of independence — never collapsed

The **108** figure is **Level 1 only**. The three levels answer different questions and none is
evidence for another:

| Level | Question | Status | Evidence / gap |
|---|---|---|---|
| **1. Operation-token independence** | Is the route chosen without reading the `op` token, a benchmark name, or a register spelling? | **measured, scoped: 108 / 255** | The 68 conclusion-converted rows plus the 40 static-structural rows; **147** rows still take a text-keyed site. `research/axis-a/structural-baseline.csv`; `research/receipts/xcii364-dynamic-structural.md` |
| **2. Specification-spelling independence** | Is the answer independent of how the specification is *written* (variable names, spelling, presentation)? | **not established** | The 68 select from the typed `Conclusion`, but the full text-keyed-site-disabled re-emission of all 255 was **not run** (T11.59.8.1), and 147 rows still read a text-keyed site. `research/receipts/xcii364-dynamic-structural.md` §7 |
| **3. Implementation independence** | Was the answer constructed without seeing the reference proof or specification (blind synthesis)? | **not established** | `independently_constructed` is **yes 0 / no 44 / unknown 211**; no withholding run. `research/axis-a/evidence-dimensions.csv`; `research/protocols/withholding.json` (`defined-no-runs`) |

**108 is not a full text-disabled proof count.** It measures that those 108 accepted tasks select
their route from a conclusion-based guard. It does **not** show that all 255 proofs survive with
every text-keyed site disabled, and it is **not** a Level 2 or Level 3 result. A proof can be
accepted while its route is text-keyed, so this figure can fall without coverage moving, and rise
without new proofs.

### What would make it established

Close the remaining **642** tasks under a single frozen compiler, with the
official evaluator returning `OK` for each and no unsupported rows, and publish the
per-task verdict CSV plus a ledger whose accepted set equals those verdicts. The
The 643 additional closures must not change the denominator or the corpus pin.

---

## The generalisation metrics (tracked separately, never collapsed)

A single number hides the difference between *what is verified*, *how the verifier is selected*, and
*how trustworthy the evidence is*. The programme tracks these axes separately; each has its own
pointer and none implies another.

| Metric | Current value | Pointer |
| --- | --- | --- |
| Accepted coverage | **256 / 898** (28.50%) | `research/axis-a/coverage-summary.json`; the 256th is `x86.bignum_madd`, receipt `xcii403-madd-closure.md` |
| Dependency-closed replay | **255 / 255** accepted; **0** of the 643 unaccepted | `research/receipts/xcii25-dependency-closed-replay.json` |
| Exact reproducibility | **211 yes / 44 no / 0 unknown** (255). Measured by a fresh 255-task emission sweep with the debug emitters rebuilt at HEAD `db32982` plus the Montgomery step-range repair: **255 rows**, `matches` **211 yes / 44 no**. The 7 former no-route tasks now emit and are recorded `matches = no`: 4 were re-adjudicated against the current emission and admitted, 3 are refused for the undefined `mmlemma`. `research/axis-a/current-emission.csv` records `compiler_revision = 7271e3118bae6f0b1bd0f8579fd9880457d59f8b` and emitter digests `c31578c0…` (arm) / `1f7170b5…` (x86), measured from the built binaries. | `research/axis-a/evidence-dimensions.csv` (`currently_reproducible`); `research/axis-a/current-emission.csv`; receipt `xcii364-evidence-repairs.md` |
| Composite evidence key (`K_proof`) | **`K_proof` 222 available / 33 unavailable**; **`K_construction` 222 available**; **`K_observation` 222 available**; `K_collection` **unknown** (ordered log, n = 255; 33 observation keys missing, so no partial collection root). Admission: **consistency 222 admitted / 33 refused**; **strict records 222 admitted / 0 refused**; strict table 0 / 255 (a projection records digests but no byte paths, so it cannot authenticate). Strict record admission also requires each record's `adjudication` event (the committed `capture.log.gz`) to carry a `CheckedVerdict.answer_sha256` and manifest `answer_fed` digest equal to the certificate bytes; a record whose transcript checked a different certificate is refused (`adjudication:answer_sha256-mismatch`) even when every record hash is recomputed. `K_proof = H(artifact, statement, certificate, semantics, dependencies, target_manifest, kernel)` — the **engine is no longer a `K_proof` input**; `K_construction = H(engine, configuration)`; `K_observation = H(K_proof, K_construction, observation_sha256, transcript_sha256, verdict)`; `K_collection = H(domain, n, MerkleRoot)` (ordered log, length-bound) | `research/axis-a/evidence-keys.csv`; `python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations`; `--check-admission` (consistency) and `--admit-strict` (strict); receipt `xcii364-evidence-repairs.md`, `xcii364-bound-adjudication.md` §9 |
| Contemporaneously bound observations (`K_observation`) | Full corpus: **255 / 255 processed; 222 admitted / 33 refused** (101 arm + 121 x86 admitted). Each record binds artifact, statement, answer, ISA semantics, dependency closure, target manifest, the exact engine binaries, the loaded HOL entry/library/scripts, the construction recipe, the actual transcript, and the authoritative adjudication event whose `CheckedVerdict.answer_sha256` / `answer_fed` digest equal the certificate bytes. The 222 records were recomputed under the split keys and the certificate binding without re-running a proof: **`K_proof` 222, `K_construction` 222, `K_observation` 222**; strict byte admission of the records is **222 admitted / 0 refused**, and every captured transcript and `capture.log.gz` was re-hashed and matched. The records name three historical adjudicator identities — `15976e51…` (184), `4b0a23a1…` (30), `c9420d10…` (8) — and the live `target/debug/adjudicate` is `1b46916d…` (rebuilt after every capture), reported as `engine_live_bytes mismatch = 222, unknown = 0`; it does not move `K_proof` because the engine is construction provenance. The historical adjudicator bytes are **not retrievable**; the two emitter identities (`c31578c0…` arm, 120 census rows; `1f7170b5…` x86, 135 rows) and the current driver `89067075…` are preserved under `.bench/historical-binaries/` and recorded in `research/axis-a/construction-binaries.csv`; the 184-capture driver `745e05cb…` is **not retrievable**. `certificate` = **240 / 255**: **29** current-artifact records carry a certificate from the current emission that supersedes the unreproduced audited answer **only for claim E11.60.1** (the historical replay row is unchanged); the **15** still without one are a subset of the 44 `construction = transplanted:*` rows (`certificate_unavailable 15 transplanted 44 subset_of_transplanted = True`). `currently_reproducible` is **211 yes / 44 no / 0 unknown** with the recorded emitter binaries restored. Remaining refusals: **33** need a theorem/tactic defined in the target's own upstream proof file (forbidden), including the three ARM p384 `_alt` Montgomery closes that reference an undefined `mmlemma`. The four Windows-ABI `ge/gt/le/lt` comparisons were repaired by binding them to the Win64 `.obj` and now admit. There is **0** remaining Windows or no-emission-route refusal. | `research/axis-a/observations/**`; `python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations`; `--bound-observations research/axis-a/observations`; `python3 tools/preserve_binaries.py --check`; receipts `xcii364-evidence-repairs.md`, `xcii364-bound-adjudication.md` §9 |
| Evidence authenticity (bytes) | artifact **255 yes**; certificate **255 yes / 0 unknown**; statement **0 yes / 255 unknown** (no byte path for the derived term); frozen descriptor **21 yes / 0 no**, relative to the **recorded inventory** — `--inventory-policy relative-to-recorded-inventory` (2 engine binaries + 1 `Cargo.lock` + 11 HOL library + 6 kernel scripts + 1 entry point = 21). This authenticates the recorded inventory; it is **not** proof that the inventory is exhaustive (`--require-inventory-policy` refuses an undeclared policy). `tools/montredc_check.ml` matches its frozen bytes (restored in T11.xcii364) | `python3 tools/evidence_dimensions.py --verify-authenticity research/axis-a/evidence-keys.csv`; `… --verify-authenticity research/sealed/frozen.json --inventory-policy relative-to-recorded-inventory --require-inventory-policy` (T11.59.3.1/.3, T11.60.1.5) |
| Name independence / structural selection (**Level 1** only) | **108 / 255** measured (42.35%): **40** static structural + **68** conclusion-converted (doubling/Montgomery/mod-condsub/mul-sqr marker); **147** text-keyed. Level 2 (specification-spelling) and Level 3 (implementation) are **not established** | `research/axis-a/structural-baseline.csv`; `research/receipts/xcii364-dynamic-structural.md`; `research/CLAIMS.md` §"Three levels of independence" |
| Metamorphic robustness | **24 / 24** adversarial (broken-code) mutants refused; semantics-preserving variants are measured separately in the next row | `research/receipts/xcii346-decoder-hardening.md`; T11.56.5.1 |
| Mutation acceptance (semantics-preserving) | **6 / 7 (85.7%)** accepted over the same seven transformations (denominator unchanged at 7); the **1** remaining refusal is the compare-operand swap + inverted branch (a contract boundary). The prior 5/7 was a **false rejection**: the partial-unroll fixture's zero-trip exit target was inconsistent, and the corrected guarded `k=2` unroll is accepted. The generated unroll suite is reported separately at **4 accepted / 5 refused of 9** in `xcii364-unrolled-decoder.md` and is **not** merged into this rate. Scope = **step-stream decoder tests**, not compiled assembly | `research/receipts/xcii364-mutation-acceptance.md` (§0 correction); `research/receipts/xcii364-unrolled-decoder.md` |
| Sealed acceptance of `x86.bignum_madd` (**the 256th**) | `CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce…`, from the sealed adjudication path (`sealed: ADMITTED: kernel rc=0, adjudicator rc=0`). Construction: structural route over the decoded x86 object, with decoded structure and kernel lemmas (`MADD_EXIT_STORE_CONSERVATION`, `MADD_EXIT_TOP_BOUND_X`, the `c4` prefix lemmas); the tactic script is agent-authored proof engineering, **not** emitter-generated and **not** transplanted from the human proof. Labels in the ledger: `solver-free` / `structural` / `generated:*` = not transplanted. **Scope:** this row raises the accepted count to 256; it is **not** part of the XCII.25 255-row dependency-closed replay, has **no bound `K_observation` record yet**, and does not change the 222/255, 211/255 or 108/255 measurements, which remain scoped to the prior 255-row population and are not recomputed here. | `research/receipts/xcii403-madd-closure.md`; `tools/x86_madd_exit.capture.ml`; `research/axis-a/coverage-summary.json` |
| Independent construction | **yes 0 / no 44 / unknown 211** (255) | `research/axis-a/evidence-dimensions.csv` (`independently_constructed`) |
| Human-proof-dependent rows (helper-dependent, excluded from independence) | **33** = **16 byte-order** + **17 arithmetic-helper**. **16 byte-order:** each needs a `BIGNUM_FROM{BE,LE}BYTES_{4,6}_CORRECT` machine-code correctness theorem taken from a sibling routine's upstream proof; recorded **human-proof-dependent, recoverable by own construction** — Tekmerion's own structural byte-order route (the 28 structural rows, XCII.33) recovers them once that route generates and inlines the helper theorems, which it does not yet do. **17 arithmetic-helper:** the helper **statement was chosen by the human proof** (`mmlemma`, `swlemma`, `p256k1redlemma`, `lemma1`, `WORD_NEGMODINV_SEED_LEMMA_16`, `BIGNUM_FROM_MEMORY_LT_P521`, `ADK_36_TAC`); even if re-proved from `RADIX_FOLD`/`ARITH`/`WORD_RULE` the provenance is **"helper statement chosen by the human proof, proof constructed independently"**, and only a helper the residual itself names counts as independent. **None of the 33 is an independent construction; all 33 are excluded from any independent-construction count.** Cross-cutting, not a new disjoint bucket: all 16 byte-order rows plus the two shift closes are within the 211 `unknown`, and 15 arithmetic-helper rows are already the 44 `no`/`transplanted` rows | `research/axis-a/evidence-refusals.csv`; receipt `xcii364-bound-adjudication.md` §10–§11 |
| Construction split (**certificate-ledger obligations only**) | **discovered 1 / certified-template 177 / templated 0**, plus **1** `template-with-discovered-ghost` — **179** certificate-ledger records over **176** emitted generated tasks (`research/axis-a/route-census.json`, emitted at `457be7c`; `discovered` = madd P3). **Recorded level (T11.60.7.1):** the `discovered 1` is the madd P3 certificate-ledger record at its **recorded level**. The emitter writes the construction-site token `discovered`, which under the T11.60.7.1 taxonomy (`DerivedCandidate` / `CertifiedDerivation` / `AdmittedTheorem`) is a `DerivedCandidate`; the route census records no certification level, so this census yields **0 certified discoveries** from its `discovered` records. A `DerivedCandidate` alone is **not** a certified discovery; the count stays **1** until a record explicitly at `CertifiedDerivation` or `AdmittedTheorem` is added. **What `templated 0` means:** none of these 179 emitter-written obligation records carries the token `templated`; it does **not** mean any answer or task was built without a template. **Reconciliation:** the separate XCII.323 `muladd10` strict dry run has 6 records the emitter writes as `certified-template 2 / templated 4`, which XCII.333 corrects to `certified-template 1 / templated 5` (the emitted ledger is not rewritten; T11.54.1.1) (`research/receipts/xcii323-strict-dryrun.md` §10). The two cover **different populations** — 179 non-strict records over 176 tasks at the 254-accepted census (no `muladd10`) vs 6 strict records for one target accepted after it — so they must not be added and neither implies the other. A complete per-obligation census over the full **255**-row accepted corpus is **not recorded** (T11.50.5.1) | `research/axis-a/route-census.json` `provenance`; `research/receipts/xcii285-route-census.md` §"Ledger provenance"; `research/receipts/xcii332-endpoint-by-construction.md` §3; `research/receipts/xcii323-strict-dryrun.md` §10 (XCII.333); reconciliation `research/receipts/xcii364-intake-execution.md` §1.1; Pilot B endpoint per `research/receipts/xcii337-pilot-b-design.md` §6 |
| Live certification stage (**outside the construction split**) | **1 live `CertifiedDerivation`** (algebraic stage only), the first in the project: the Montgomery outer pass after the prologue limb is absorbed, relation `B·Z′ − Z − q·N = 0` with `e` internal, minted through `VerificationEvidence` with checker `arith_derive::check::EliminationCertificate::check/v1`; the stage is **kernel-witnessed** by `MONT_PROLOGUE_FOLD` (canonical statement SHA-256 `366c470f…`, committed in `research/axis-a/conservation-lemmas.json`) bound to that per-pass relation, and `level() == certified-derivation` is asserted by test. A Rust-only replay with no kernel witness is recorded at the lower `replayed-derivation` level and is not a certified discovery. The corresponding kernel fact `MONT_PROLOGUE_FOLD` is an instance of the already-proved `OUTER_SHIFT_FOLD` and reports `hyps=0 stamp=[1; 2; 3]`. **Scope:** this is an algebraic derivation, **not** a `MachineSemanticCertified` theorem, **not** an admission event, and **not** a benchmark row; it changes no accepted-coverage, evidence or construction-split number, and the census above still yields **0 certified discoveries** because no certificate-ledger record is at `CertifiedDerivation`. The old residual form (`B·T′ = T + n·d + R·a + e`) is now refused by construction, and the `u = 0` route does not reproduce the absorbed relation | `research/receipts/xcii367-mont-prologue-fold.md`; `research/receipts/xcii378-kernel-witness.md`; `research/axis-a/conservation-lemmas.json`; `tools/conservation_check.ml` (`MONT_PROLOGUE_FOLD`); tests `the_montgomery_prologue_is_absorbed_and_promoted_to_a_certified_derivation`, `a_recorded_kernel_witness_promotes_to_a_certified_derivation`, `a_rust_only_replay_is_below_certified`, `a_tampered_kernel_digest_is_refused`, `a_kernel_witness_for_another_relation_is_refused`, `without_prologue_absorption_the_entry_carry_survives_and_is_not_the_absorbed_relation`, `forcing_exact_truncation_does_not_reproduce_the_absorbed_relation` |
| ADX distributed-carry candidate (**outside the construction split**) | **1 derived candidate**, not a certified discovery and not an accepted proof: `ADX_LABEL DerivedCandidate certified=false accepted=false` on the Go `addMulVVW1024` ADX path. The construction split above is **unchanged** at **discovered 1 / certified-template 177 / templated 0** (with its 1 `template-with-discovered-ghost`), i.e. the recorded-level **discovered 1** remains the madd P3 record. The candidate is the combined per-iteration relation `r_i + B*(F_i+O_i) = l_i + h_{i-1} + z_i + F_{i-1} + O_{i-1}` with effective carry `c_{i+1} = h_i + F_i + O_i` and `c_0 = 0`, obtained by exact composition of decoded `ADCX`/`ADOX` equations with separate `CF`/`OF` reaching definitions; the formula was not supplied as a template. The **generic** Go path remains an **obstruction**: the single-carry lifter refuses its 32 carry writers, and its one-iteration composition retains top-word carries (`B^2*c2`/`B^2*c4`), so a bound-aware slice/top-carry discharge is still missing. The range `0 <= c <= y < B` is an **arithmetic consequence** of the prefix conservation, **not engine-derived**, and is recorded as an obstruction. This row adds no certified discovery, no accepted proof, and changes no accepted-coverage or evidence number | `research/receipts/xcii364-go-adx.md` |
| Proof-checking cost | `muladd10` **0.997032×** the human reference; Curve25519 add **0.4698×**, sub **0.6894×**, neg **1.2242×** | `README.md` Results; `research/receipts/xcii343-muladd10-cost.md` |

Reading the table: a proof can be accepted (255/898) and be byte-reproducible
at the census revision (211 `yes`; after the Montgomery range repair the rebuilt emitters give
**211 `yes` / 44 `no` / 0 `unknown`**)
while being routed by a benchmark name (147 text-keyed) and built without blind
independence (0 `yes`). Conversely, a structural route can produce an incomplete
proof. The research objective is to move all of these axes in the right direction
at once, and to replace the static structural count with the **measured** dynamic
one before any stronger claim is made.

---

## (ii) 898/898 dependency-closed assurance

### The claim, precisely

**Asserted:** every accepted answer is *dependency-closed* — replayed in a
**genuine** pinned s2n-bignum session (not the benchmark's `CHEAT_TAC` context),
the derived theorem uses exactly the three standard HOL axioms
`{ETA_AX, SELECT_AX, INFINITY_AX}`, with zero hypotheses and zero free variables.
At full scope this would hold for all 898 tasks.

**Not asserted:** that coverage is 898/898 (claim i), that the answers are
independent (claim iii), or that the evaluator's `OK` alone establishes this. An
official `OK` is "valid under the benchmark's declared environment"; it is not a
dependency-closed result (`README.md`: "`OK` therefore means 'valid under the
benchmark's declared environment', not 'valid from an empty base'").

### Required evidence

- A genuine-session replay for every accepted answer, recording the exact axiom
  mask, hypotheses and free variables, with the upstream session's own
  `CHEAT_TAC`-free status demonstrated.
- A statement and object identity binding per row, so a replay of yesterday's
  answer cannot be credited to today's bytes.
- At 898 scope, the same replay over all 898 accepted answers.

### Current status

`research/receipts/xcii25-dependency-closed-replay.json` records:

```
"foundational_closure": {
  "closed": 255,
  "total": 255,
  "distinct_masks": [[1, 2, 3]],
  "current_artefact_closure": { "closed": 255, "total": 255, "reused": 82, "re_run": 173 }
}
```

and every one of its `rows` (the historical rows plus the XCII.321 extension row) is
`status: PASS` with `axiom_mask_ids [1,2,3]` and
`nhyps 0`. (The 256 raw rows include the two historical `madd` rows; XCII.255
rebinds the ARM row to the re-emitted XCII.245 bytes and re-runs it in the genuine
session, while the x86 row is not part of that replay — it was superseded at the
time. The independent XCII.438 emitter-only answer is a separate 256th
`CheckedVerdict`, not a row of this 255-row replay, so the current-artefact set
here is the 255 answers that include the XCII.321 `muladd10` replay.)
`README.md` states: "**255/255** are dependency-closed when replayed in the genuine
pinned upstream session (axiom mask exactly `{ETA_AX, SELECT_AX, INFINITY_AX}` …)".
The 256th (`x86.bignum_madd`) is a sealed `CheckedVerdict` with the same `[1,2,3]`
mask and zero hypotheses. It is **not** part of this 255-row replay; a record-level
strict admission from its historical capture now succeeds (`--admit-observation` →
`admitted 1`), but table/`evidence_key` admission remains outstanding because the fold
reports `certificate-no-recorded-emission-row` and is blocked by a stale `xcii329`
engine binding (`xcii473-strict-admission-from-capture.md`). It is **checked**, not yet
table-admitted.

So the claim is established **conditionally on the 255 accepted answers**, and is
**not** established at 898/898: 642 tasks have no answer to replay. It is a
statement about the accepted set, not about the corpus.

### What would make it established

Provide dependency-closed replays for all 898 tasks, which requires first closing
claim (i) for the missing 642 and then replaying each through the genuine session
with the same axiom mask, zero hypotheses and bound identities. Replaying the same
255 twice does not advance the 898 denominator.

---

## (iii) Independent synthesis under a verified withholding protocol

### The claim, precisely

**Asserted:** each answer was **constructed** without the constructor having access
to the human target proof (or a pre-proved equivalent theorem), and that
withholding was verified under a preregistered protocol — not merely
"construction = generated" and not "two runs produced identical bytes".

**Not asserted:** that the answer is correct (claims i/ii), that the compiler was
frozen (claim iv), or that textual similarity to the upstream proof measures
independence. Identical output from one compiler proves *deterministic
reproducibility*, not independence; a `transplanted:*` row used the human proof
body and is `no` by definition.

### Required evidence

- A verified record per task under
  [`protocols/withholding.json`](protocols/withholding.json): the withheld artefact
  names and their SHA-256 digests (human target proof and any pre-proved
  equivalent), the verifier, the run id, and a receipt whose digest is recomputed.
- `tools/evidence_dimensions.py --check-withholding` passing on that record.
- No such record means `unknown`; an invalid record means `no`.

### Current status

`research/axis-a/evidence-dimensions.csv` gives, over the 255 accepted rows:

```
independently_constructed: yes = 0, no = 44, unknown = 211
```

The 44 `no` rows are the disclosed `construction = transplanted:*` answers. The 211
`unknown` rows are generated rows for which no withholding run exists.
`research/protocols/withholding.json` is explicitly `"status": "defined-no-runs"`.
`README.md` records the current ledger origin split as **212 generated / 44
transplanted / 0 unrecorded** (211/44 over the prior 255 rows) and states that this is a supported-surface evaluation, not blind
generalisation. The 256th (`x86.bignum_madd`) is a templated close with one
routine-specific hand-authored text; it is explicitly `independently_constructed:
false`. The XCII.104 receipt (`research/receipts/xcii104-evidence-key.md`)
records the then-current `yes=0, no=44, unknown=209`.

So **zero** answers are currently established as independently synthesised.

### What would make it established

Run the withholding protocol for each task: an external party (or a process that
has not seen the target proof) supplies the object and specification, the human
proof and any pre-proved equivalent are hashed and kept out of the construction
path for the whole run, a verifier records the result, and the receipt digest is
recomputed. `independently_constructed = yes` only when that record is valid. The
211 generated rows of the prior 255-row audit (plus the 256th `x86.bignum_madd`)
would each need such a record; the 44 transplants cannot become
`yes` under this protocol, because they used the human proof body.

---

## (iv) Generalisation to unseen code with a frozen compiler

### The claim, precisely

**Asserted:** a compiler **frozen before** the target is seen (tag and digest
recorded) constructs accepted proofs for targets it was not developed against —
withheld families (S2), post-freeze new binaries (S3), and ultimately externally
supplied industrial routines (S4), under the admission conditions in
[`protocols/evaluation-tiers.md`](protocols/evaluation-tiers.md).

**Not asserted:** that success on the public corpus (S1), even at 898/898, is
generalisation. The public corpus was read during development, so re-running it is
reconstruction, not transfer. A frozen run on a family whose proofs the developer
has already read is development data, not a sealed result.

### Required evidence

- A freeze tag and engine digest pushed **before** the run, plus the manifest and
  environment digests.
- Targets not used during development, including deliberately wrong binaries and
  specifications; validation proofs withheld from the construction engine.
- Per-task `proved` / `refused` / `crashed` outcomes, with "cannot prove"
  distinguished from "counterexample found", and independent adjudication of any
  emitted answer.
- The S2, S3 and S4 admission conditions in the tier protocol, each with the
  supplier identity and transfer record.

### Current status

- The **harness is built**: `tools/sealed_bench.py`, protocol
  [`protocols/tekmerion-sealed.md`](protocols/tekmerion-sealed.md), synthetic
  self-test corpus under `tests/fixtures/sealed/`, and six tests in
  `tests/sealed_bench.rs`.
- The protocol states its own status: "machinery and protocol only. No sealed
  evaluation has been run and no sealed result is claimed."
- `research/axis-a/sealed-results.csv` contains **three** rows, all
  `synthetic=true`; no real withheld family exists in the repository.
- `TODO.md` T11.23.10 records "**Harness built, evaluation not run (XCII.141)**"
  and lists what is still missing: an external supplier, a frozen engine that
  consumes the supplied object and specification, real withheld proofs, a real
  sealed family, and independent adjudication.
- Separately, a **same-shape sibling transfer** is kernel-checked: the unmodified x86 `madd`
  close emits an answer for a five-of-eight-role register rename, and the sealed kernel returns
  `CheckedVerdict` with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`; strict admission is refused
  only by `ObjectMismatch` against the pinned original object. The all-eight-role variant A and all
  50 seeded register-permutation variants are also kernel-checked (`===CLOSED===`,
  `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`), with **0** strict admissions (27
  `ConclusionMismatch`, 23 `ObjectMismatch`). This is a generality/robustness test on renamed
  siblings, **not** an S2–S4 held-out result and **not** independent synthesis
  (`independently_constructed: no`); coverage is unchanged.
  `research/receipts/xcii460-sibling-transfer.md`, `research/receipts/xcii474-kernel-variant-checks.md`.
- The 255 accepted answers are **S1 with disclosed exposure**, not S2–S4.

So there is **no** generalisation result at any tier beyond S1.

### What would make it established

Execute S2 first: withhold at least one whole family during development, freeze the
engine by tag and digest, run once, and record per-task pass/fail with independent
adjudication. Then S3 (equal implementations supplied after the freeze, equivalence
to the original proved via `ensures2`/`equiv.ml`, then the frozen compiler on the
variant bytes) and S4 (externally supplied industrial routines with no
project-specific source change). A refusal or a crash is a reportable result, not a
failure to hide.

---

## (v) Frontier superiority under matched budgets

### The claim, precisely

**Asserted:** under a preregistered, matched-budget comparison against strong
contemporary baselines, Tekmerion achieves a defined superiority — the programme's
targets are ≥20 % relative coverage improvement at equal compute, ≥2× cost
reduction at matched coverage, and **0** invalid accepted theorems — with sealed
generalisation required.

**Not asserted:** superiority from a single-routine, in-sample cost comparison; a
same-engine comparison is a *structural* result, not a frontier result; and
inference counts are not wall-clock speedups. A cost win on three routines that
were developed against does not establish frontier superiority.

### Required evidence

- Preregistered arms A0–A8 (`TODO.md` T11.11.1) with equal library, semantics,
  candidate grammar and compute budget.
- Live search decisions for the DSFB arms (not post-hoc trajectory measurement),
  with shuffled-residual, disabled-temporal-channel, incorrect-dependency and
  matched-compute controls.
- CPU, wall, memory, solver calls, kernel calls, certificate size and human
  intervention, with development effort and amortised reuse reported separately.
- Sealed generalisation (claim iv) before any frontier claim.
- A negative result published as a result if DSFB does not beat conventional
  refinement.

### Current status

- No causal experiment has been run. `TODO.md` T11.11 lists every arm and control
  as open; the workstream table records "Experimental validation … `[ ]` not
  started — no frontier arm run (no credentials)".
- The only cost evidence is scoped and **in-sample**: `README.md` reports ARM
  Curve25519 add 740,901 vs 1,576,920 (human on Tekmerion's engine, 0.4698×),
  subtraction 683,597 vs 991,532 (0.6894×), and negation 688,058 vs 562,053
  (1.2242×, i.e. a loss). These are task-only primitive-inference counts on one
  simulation engine, for three routines used during development; they are not a
  comparison against a frontier system at a matched budget.
- There is no receipt for a causal result.

So the claim is **not established**; the current status is "some scoped structural
cost advantages on three in-sample routines; no frontier or causal result".

### What would make it established

Run the preregistered causal experiment under matched budgets with the required
controls, publish every metric separately, require sealed generalisation, and adopt
the stated thresholds *before* seeing the outcome. If no arm clears the published
bar, the result is "stop", not a reframed null.

---

## Standing non-claims

These sentences must not be inferred from any file in this repository:

- "898/898" is a **target**, not a current result. The current coverage is 256/898.
- "255/255 dependency-closed" is scoped to the prior 255-row accepted set; it is
  not 898/898 assurance, and the 256th (`x86.bignum_madd`) is **checked**, not in
  that replay.
- No answer is currently `independently_constructed = yes`.
- The sealed harness is machinery; no sealed evaluation has been run.
- No causal or frontier-superiority result exists.
- Coverage, dependency closure, deterministic reproducibility, and textual
  similarity are four different properties and none implies another.

---

## Manifest completeness (reporting rule)

This section is a reporting rule, not a sixth claim. It binds any statement made about an
environment manifest in this repository.

> **Completeness of an environment manifest is relative to its declared components, not proof of
exhaustive system-dependency closure.**

Observed component counts from the manifest run recorded in
[`receipts/xcii168-observation-honesty.md`](receipts/xcii168-observation-honesty.md) §4.4 (source
of the numbers; that receipt reports them verbatim from the sealed image):

| Manifest | Hashed | Closure | Note |
|---|---|---|---|
| Logical library | **6** hashed | **complete** | complete over its declared components |
| Kernel | **4** hashed | **complete** | complete over its declared components |
| Execution environment | **13** hashed + **3** declared unhashed | **open** | findlib stdlib interfaces, system linker, system libc are declared unhashed |

Accordingly, the library and kernel manifests are complete **over their declared components**; the
execution manifest is honestly open. None of these counts is a proof of exhaustive system-dependency
closure.

---

## Statement correction (append-only, T11.66.1, 2026-12-09): Go addMulVVW1024 r2 -> r3

The Go `addMulVVW1024` statement `research/specs/go-addmulvvw-statement-r2.txt`
(sha256 `bd9cb0b7...`) is **logically false as written**. Its top level is a bare
universal conjunction, not an implication, so it asserts every premise —
including `pc < 2 EXP 64` — for every state. `pc = 2 EXP 64` falsifies it.

**Superseded by `research/specs/go-addmulvvw-statement-r3.txt`** (sha256
`32ba3726...`), whose top level is `!vars. A ==> C`, with `A` the premise
conjunction (13 premises plus the `PRE` and `POST` definitions) and `C` the two
`ensures x86` clauses. `r2` is preserved unchanged and **must not be used for
proof construction**. The top-level structure gate refuses `r2` with the
`pc = 2 EXP 64` witness; `r3` is accepted by the structure, concrete and mutation
gates. Receipt: `research/receipts/xcii404-go-r3.md`.

This correction changes no benchmark row, count, or sealed result.

---

## Hand-choice count (append-only, T11.70.7, 2026-12-10)

`tools/hand_choices.py` totals the hand choices recorded in
`research/axis-a/construction-records/*.json`: the chosen premises plus the
terminal stitch facts, read from `hand_choices.count` and cross-checked against
the two arrays. It refuses a record without a count; it never infers one.
Current output (verbatim from the tool):

| Row | Hand choices |
|---|---|
| `x86 madd` | **18** (12 premises + 6 terminal-stitch facts) |

**Total: 18** across the one construction record.

The count measures **chosen premises, not proof size**. It is not a count of
kernel steps, lines, or obligations discharged. A row with **zero** hand
choices is the **level-3 claim** ("from the decoder and the certificates
alone"); it is reported as `0`, not treated as missing data. Because the tool
refuses a record that lacks `hand_choices.count`, a genuine zero row and an
unreported row cannot be confused. Receipt: `research/receipts/xcii416-assurance-tests.md`.

## Hand-choice count correction (append-only, T11.72.7, 2026-12-10)

The T11.70.7 entry above records the historical `18`. The tool has since been
extended to separate **routine-specific hand-authored emitter text** from
**still-hand-supplied historical items**. Current output (verbatim):

| Row | Hand choices |
|---|---|
| `x86 madd` | **1 routine-specific hand-authored text** (`PASS_CLOSE_TACTIC`, 712 lines, keyed on `VarArith::Madd`) + **0 still-hand-supplied historical items** |

The 18 historical items underneath are **13 derived** and **5 no longer needed**
(0 still hand-supplied); they remain in the record's `premises` and
`terminal_stitch_facts` arrays so the history is not erased. The count is
**templated**, not discovered: `independently_constructed` is **false**. This is
not "zero hand choices". Receipts: `research/receipts/xcii438-emitter-closing.md`
§7 and `research/receipts/xcii443-docs-audit.md`.
