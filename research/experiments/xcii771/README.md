# XCII.771 — T11.119.7 cmul mutation survivors through emission and kernel

Row `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` (private dev corpus,
`research/dev-corpus/cmul/`). Nine fast-search survivors from XCII.747
(`M011, M039, M041, M053, M080, M081, M083, M086, M100`) were each:
assembled into a mutated object, passed through emission, and then passed
through the real sealed capture/adjudicator kernel path with the newly emitted
answer under `tools/cap.sh --timeout 900 8G` and a preregistered per-mutant
attempt budget of 1. Every step was sequential; no retries.

## Result

**0/9 survivors close with the newly emitted answer.** The equivalence claims
from the fast concrete model are not confirmed under emission+kernel. The
survivors stay recorded as defects, not dropped.

Two concrete constructor/specification weaknesses were observed:

1. **Current frozen emitter refuses the row's legacy guard.** `target/release/emit`
   (sha256 `70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f`)
   matches `research/sealed/frozen.json` and returns rc=1 on all nine mutated
   objects (and on the original): `constant-multiply-mod query requires
   full-reduction guard \`a < p_cmul_dev_n6\`; found []`. The committed query
   guards `a < 2 EXP 320`, the pre-T11.115.3 product-below-modulus shape.
2. **Archived XCII.716 emitter answer does not reproduce and is rejected.** The
   archived XCII.716 frozen release emitter (`c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f`,
   verified against `research/sealed/artifacts/sha256/c4dee837...xz`) emits an
   answer for each mutant (rc=0), but the answers differ from the original
   `.bench/t111142/emit_arm_n6.answer` (`ebffdb9f...`, 409,816 B), because the
   emitted answer inlines the current `tools/bridge_cmul.ml` (full-reduction
   close, T11.115.3). Even the unmutated original object re-emits as
   `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4`
   (447,961 B). Feeding these newly emitted answers to the kernel gives
   `sealed_capture_rc=5` (adjudicator rejected, tactic exception) on all nine:
   six fail on the full-reduction guard check, three fail earlier with
   `RAND_CONV: Not a combination` after the mutated accumulator span changed.

## Per-mutant outcomes

| mutant | mutation | archived emitted answer sha256 | bytes | current frozen emission rc | kernel sealed_capture rc | kernel status | tactic exception |
|---|---|---|---:|---:|---:|---|---|
| M011 | drop instruction 10: adc	x22, x22, xzr | f6bd0a8ca54fe1b49a3aa3ac4dbd2d19e24b0dd92c5b2501ec4ebb134bdebf4f | 447958 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M039 | drop instruction 38: umulh	x22, x8, x1 | 78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d | 447958 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M041 | drop instruction 40: adc	x22, x22, xzr | 78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d | 447958 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M053 | flip instruction 10: adc	x22, x22, xzr -> add x22, x22, xzr | 0192a91366002abceba16ed14593b73f68797d68e25a26f87f5c73ded1c129cd | 447958 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M080 | flip instruction 37: mul	x21, x8, x1 -> umulh x21, x8, x1 | b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4 | 447961 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M081 | flip instruction 38: umulh	x22, x8, x1 -> mul x22, x8, x1 | b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4 | 447961 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M083 | flip instruction 40: adc	x22, x22, xzr -> add x22, x22, xzr | ca1739eef7dc83f1ff52b2489dd3129ae631786273fbdd97c54c5a38846a454f | 447958 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M086 | swap dependent instructions 10,11: adc	x22, x22, xzr ; mov	x20, x22 | a09dcc9165e7e90b8ad979fa429e381d3eb75d99da0c7e670197b65bd6a5e773 | 447961 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M100 | swap dependent instructions 39,40: adds	x21, x21, x20 ; adc	x22, x22, xzr | b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4 | 447961 | 1 | 5 | killed_kernel_or_adjudicator | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |

Ledger validation: all nine `attempt-ledger.json` files validate
(`attempt_ledger validate (native)` rc=0, `attempt_budget check-ledger (native) --budget 1
--target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` rc=0, outcome `refused`,
attempt_budget 1, attempts 1, failure_class `tactic_exception`).

## Evidence map

- `mutants.json` — row metadata, 9 exact mutant definitions, rendered source/object digests, assembly commands.
- `emission-results.json` — exact emission commands, rc/stdout/stderr, emitter identities, answer digests/byte counts vs original.
- `kernel/<MID>.json` — exact mutation-harness kernel records (`result.json`).
- `attempt-ledgers/<MID>.json` — exact `attempt-ledger.json` copies.
- `transcripts/<MID>.txt` — exact transcript copies matching ledger digests.
- `defect-ledger.json` — one entry per survivor with prior claim, observed emission/kernel outcome, and concrete weakness.
- `results.json` — consolidated results and ledger-validation outputs.
- `tooling-incident-M011.json` — an initial M011 invocation failed before kernel launch (rc=127, doubled relative workdir path); fixed in `src/tools/mutation_harness.rs (native)`; a fresh preregistered budget-1 run at the normal workdir is the recorded outcome.

No human proof file was opened or read; `research/axis-a/proof-consultations.jsonl`
remains 0 lines. No `src/**` file was changed. No claim of general equivalence
beyond the stated row/precondition is made; the fast-model equivalence claims
remain unconfirmed by emission+kernel because the row/emitter/bridge are
mismatched. No coverage/admission claim is made.
