# XCII.772 — T11.119.8 sampled mutation harness over the 246 self-contained accepted rows

- **Task:** T11.119.8 (P0) Extend the mutation harness from one row to a
  representative sample of the 246 self-contained accepted rows.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`; **branch:** `staging`.
- **State at write time (`sh tools/receipt_state.sh`):**

```text
base=c586507cb97b465f6e18b690779e704438f5483d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

This task leaves commit/push and remote operations to the orchestrator after verification.

## 1. Result in one line

A deterministic stratified sample of **48 rows** from the **246**
self-containment-admitted population (the **33** pending-repair/unbound rows
are excluded before selection) was generated with a fixed seed and
stratum-aware inclusion probabilities. All **48** sampled rows received two
actual specification mutants (weakened conclusion and loosened precondition):
**96/96 statement mutants were refused** by both committed SHA-256 binding and
`tools/sealed_capture_binding.sh lookup` (`rc=4`, zero accepted defects). For
instruction mutation, **6** ARM rows compiled and derived a concrete
specification oracle under the existing straight-line concrete model; they
produced **309** drop/flip/swap instruction mutants, of which **293 were
killed** and **16 survived as explicit defect-ledger entries** (all classified
with structural equivalence/candidate-equivalence reasons; none silently
dropped), score **293/309 = 94.82%**. The remaining **42** sampled rows are
honest instruction-mutation blockers (**27 x86** unsupported architecture,
**15 ARM** concrete-model unsupported), excluded from the instruction score
denominator. No human proof file was opened or listed; the proof consultation
log remains **0 lines**. The bounded concrete oracle is not a proof
(`proves_correct=false` throughout); no kernel, emission, sealed-capture, or
coverage/reserve/admission/soundness claim is made.

## 2. Deterministic sample and selection rule

- **Population:** `research/axis-a/self-containment-admission-status.json`
  (`246` rows with `strict_admission_eligible=true` and
  `classification=self_contained_accepted`; `33` rows with
  `classification=pending_repair_unbound` excluded and listed in
  `research/experiments/xcii772/sample.json`).
- **Seed:** `T11.119.8:xcii772:seed-v1`.
- **Strata:** `(arch, op_class, provenance, construction_kind)` where
  `op_class` is a documented grouping of the coverage `op` column (the full
  mapping is embedded in `selection_rule.op_class_groups` in `sample.json`)
  and `construction_kind` is the text before `:` in `coverage.construction`
  (else `none`).
- **Allocation:** `quota_s = sample_size * N_s / N`; every non-empty stratum
  receives `max(1, floor(quota_s))`; deterministic surplus/remainder
  adjustment reaches exactly `sample_size=48`; within a stratum rows are
  ordered by ascending `sha256(seed + "|" + task)` (tie by task) and the first
  `n_s` are taken. This rule depends only on committed metadata and never on
  mutation outcomes; the sample was not hand-picked after seeing results.
- **Composition:** 35 strata; sample size 48 (19.51% of 246); architecture
  **21 ARM / 27 x86**; op-class **addsub 16, modhalf 5, mulmont 10, mux 3,
  word 9, compare 3, endian 3** (counts over both architectures; per-arch
  breakdown in `sample.json`/`report.md`); provenance **structural 24,
  ported 13, mixed 11**; construction kind **generated 43, transplanted 5**.
  Inclusion probabilities range from **1/10** to **1/1**; full per-stratum
  population/sample/inclusion counts are in
  `research/experiments/xcii772/sample.json` and `report.md`.
- **Determinism:** two selector runs and the committed sample are byte-identical
  (`cmp rc=0`, same SHA-256 below).

## 3. Inputs per selected row

Every selected row records its exact observation/answer/statement/object/source
paths and digests in `research/experiments/xcii772/sample.json` and
`research/experiments/xcii772/results.json` (`rows[].inputs`):

- answer certificate bytes: present and SHA-256 equals the admission digest;
- statement bytes: present and SHA-256 equals the observation statement file
  digest; expected conclusion digest matches `expected-statements.csv`;
- object: present and SHA-256 equals the observation artifact digest;
- source: derived as the sibling `.S` of the observation `.o`/`.obj` artifact
  under `.bench/s2n-bignum/...` (non-proof source path only), present for all
  48 rows, SHA-256 recorded; preprocessing command is
  `cpp -E -I.bench/s2n-bignum/include -xassembler-with-cpp -P <source>` with
  the preprocessed SHA-256 recorded for evaluated instruction rows.

`results.json` reports **0 rows with input problems**; no answer, statement,
object, or source was missing or digest-mismatched in the sample. No path under
`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, or `.bench/toplevel-thms/*.ml`
was read; the tool's shared path guard refuses those paths before any read and
tests assert the refusal.

## 4. Instruction mutation results (bounded concrete oracle)

The only oracle used for instruction mutants is
`tools/concrete_counterexample.py` (straight-line ARM subset, bounded,
`proves_correct=false`; `seed=77211908`, `random_cases=32`, `minimize=false`),
driven through the mutation harness operators (drop/flip/swap, with additive
ARM effect/flip support in `tools/mutation_harness.py`). This is an explicit
bounded concrete/spec oracle, **not a proof**; no kernel/emission capture was
run for sampled mutants.

### Aggregate instruction accounting

- rows evaluated: **6**; rows refused/blocked: **42**;
- mutants generated: **309**; killed: **293**; survived: **16**;
- blocked mutant evaluations: **0**;
- score denominator (evaluated killed+survived, blocked rows excluded):
  **309**; mutation score: **293/309** (94.82% as `round(293/309*100, 2)`);
- refusal classes: `unsupported-arch-concrete-model=27`,
  `concrete-model-unsupported=15`.

### Evaluated rows (per-row instruction score)

| task | generated | killed | survived | blocked | score |
|---|---:|---:|---:|---:|---:|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | 47 | 46 | 1 | 0 | 46/47 |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | 50 | 46 | 4 | 0 | 46/50 |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | 67 | 66 | 1 | 0 | 66/67 |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | 47 | 45 | 2 | 0 | 45/47 |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | 49 | 45 | 4 | 0 | 45/49 |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | 49 | 45 | 4 | 0 | 45/49 |
| **total** | **309** | **293** | **16** | **0** | **293/309** |

For all six rows the baseline unmutated routine returned
`no_counterexample_found` on the derived statement specification (never a
proof; `proves_correct=false`). Killed mutants carry an actual bounded
counterexample in `results.json` (values/expected/observed, alias mode).

### Survivor defect ledger (16 entries; none dropped)

Every survivor appears in `results.json` `survivors` and in each row's mutant
entry with `defect_ledger_entry=true`, `status=survived`, and an explicit
`defect`/`equivalence_reason`. The 16 entries fall into four structural
classes; these are candidate-equivalence classifications, not machine-proved
equivalences, and all remain recorded defects:

| class | count | entries | recorded analysis |
|---|---:|---|---|
| commuting disjoint stores (`stp` swap) | 6 | add_p25519 `M047`; mod_p384_6 `M049`,`M050`; neg_p25519 `M047`; optneg_p256 `M049`; optneg_sm2 `M049` | the swapped `stp` stores write distinct output offsets with no intervening read; order is unobservable under the postcondition |
| `cmp`↔`cmn` against zero | 6 | mux_6 `M026`; neg_p25519 `M032`; optneg_p256 `M027`,`M036`; optneg_sm2 `M027`,`M036` | both set the same Z/N flags for zero comparison; the downstream `csel` consumes only `eq`/`ne`, so C/V differences are unobservable |
| `sbcs`→`subs` in `optneg` | 2 | optneg_p256 `M033`; optneg_sm2 `M033` | the preceding `subs` subtracts from the all-ones constant register and never borrows, so zero borrow-in makes `sbcs` identical to `subs` on all inputs (structural, not machine-proved) |
| adjacent `adcs ..., xzr` swap in `mod` | 2 | mod_p384_6 `M046`,`M047` | the `csel` selects the computed chain only when the final carry is 1, which requires the high source limbs to be all-ones; under that condition both `adcs` orders produce identical limbs and when carry is 0 the `csel` keeps the original input (structural, not machine-proved) |

No survivor was treated as a kill, hidden, or silently excluded; no fragile
specification gap was observed in the evaluated rows, while the bounded oracle
does not prove equivalence.

### Instruction blockers (42 rows; excluded from denominator)

- `unsupported-arch-concrete-model` (**27** x86 rows): exact detail in each row
  is `concrete_counterexample models arm only; x86 row is refused, not counted
  as killed`. Actual source/object digests are still recorded in `inputs`.
- `concrete-model-unsupported` (**15** ARM rows): parser/compiler refusal with
  exact reason/detail recorded per row, e.g.
  `arm.bignum_bigendian_4...`: `unsupported-instruction: line 1: mnemonic 'ldrb' not modelled`;
  `arm.bignum_demont_p256...`: `unsupported-instruction: line 3: mnemonic 'lsl' not modelled`;
  `arm.bignum_sqr_p521_alt...`: `malformed-memory: bad memory operand '[sp, #-16]!'`.
  These are honest blockers, never kills.

## 5. Specification statement mutants (48 rows, 2 per row)

Each sampled row's committed statement was mutated deterministically by
`tools/sampled_mutation.py` (using the statement's actual top-level binder):

- `S1` `weaken_conclusion`: replace the postcondition with `(\s. T)` /
  `(\s'. T)` (trivial postcondition; strongest conclusion weakening);
- `S2` `loosen_precondition`: replace the precondition with `(\s. T)`
  (assume nothing about the entry state).

Actual result: **96 statement mutants generated, 96 refused, 0 accepted
defects**, refusal score **96/96**. Every mutant was refused both by local
SHA-256 statement mismatches and by `tools/sealed_capture_binding.sh lookup`
against a scratch manifest built from committed observation digests
(`rc=4`; e.g. actual stderr for the first sampled row:
`sealed-binding: query sha256 288d3a37ff0fc42c4a14419caab3befc34e5f1b1bff390bfd45a5b1179768fdf does not match the sealed query cba13eea9120bf1a258dcce6fb4bafcad29c9ab74c8efb7c1620f1531fc26942`).
Statement mutants are refused by the digest/binding checker; they were not
parsed by HOL in this task, and no kernel claim is made.

## 6. Per-row table (all 48 sampled rows)

Instruction result is `killed/survived/blocked` with score, or `refused`
(excluded); statement result is `refused/total` (statement score is `2/2` on
every row).

| task | arch | instruction | statement |
|---|---|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | arm | evaluated 46/1/0 = 46/47 | 2/2 refused |
| `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | arm | refused: concrete-model-unsupported (`ldrb`) | 2/2 refused |
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | refused: concrete-model-unsupported (`lsl`) | 2/2 refused |
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | arm | refused: concrete-model-unsupported (`bcs`) | 2/2 refused |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | arm | refused: concrete-model-unsupported (`extr`) | 2/2 refused |
| `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | arm | refused: concrete-model-unsupported (`ldrb`) | 2/2 refused |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | arm | evaluated 46/4/0 = 46/50 | 2/2 refused |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | arm | refused: concrete-model-unsupported (`umull`) | 2/2 refused |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | arm | refused: concrete-model-unsupported (`cbz`) | 2/2 refused |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | arm | evaluated 66/1/0 = 66/67 | 2/2 refused |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | arm | evaluated 45/2/0 = 45/47 | 2/2 refused |
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | arm | refused: concrete-model-unsupported (`cbz`) | 2/2 refused |
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | arm | refused: concrete-model-unsupported (`cbz`) | 2/2 refused |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | arm | evaluated 45/4/0 = 45/49 | 2/2 refused |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | arm | evaluated 45/4/0 = 45/49 | 2/2 refused |
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | arm | refused: concrete-model-unsupported (`cbz`) | 2/2 refused |
| `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | arm | refused: concrete-model-unsupported (`cset`) | 2/2 refused |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | arm | refused: concrete-model-unsupported (`malformed-memory`) | 2/2 refused |
| `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | arm | refused: concrete-model-unsupported (`csetm`) | 2/2 refused |
| `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | arm | refused: concrete-model-unsupported (`csetm`) | 2/2 refused |
| `arm.word_ctz.WORD_CTZ_CORRECT` | arm | refused: concrete-model-unsupported (`mvn`) | 2/2 refused |
| 27 x86 rows (listed in `results.json`/`report.md`) | x86 | refused: unsupported-arch-concrete-model | 2/2 refused |

## 7. Files changed/new (hashes and sizes)

All evidence blobs are below 8 MiB (8,388,608 bytes); largest is
`results.json` at 1,032,623 bytes.

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/mutation_harness.py` | additive ARM effect/flip support and ldp/stp modeling (backwards compatible; existing 15 tests green) | 77,316 | `896d04942bcc11b44e23288db5544970ba561e80ec8087afe41ff6dceb0854a6` |
| `tools/sampled_mutation.py` | new deterministic sampler, concrete spec oracle, mutation runner, report generator and `--check` | 91,038 | `66fb9adbe143f725270c80f3c565458976446d211a7524c74e28a19f42efccab` |
| `tests/test_sampled_mutation.py` | 13 new permanent tests: sampling determinism/exclusions, no-proof-path access, refusal classification, score accounting, survivor ledger, report determinism/`--check` | 16,430 | `1a2c4f72c19f4063991e73a54eaf01ab76a82cc80f8d688a7acbee34fdbdcc70` |
| `research/experiments/xcii772/sample.json` | deterministic sample JSON | 93,572 | `91f32f66f565585ea64ca2cf744b64d39ed2a69f136b145572e043ac93ccf46d` |
| `research/experiments/xcii772/results.json` | per-row inputs, mutants, counterexamples, survivor/defect ledger, aggregate | 1,032,623 | `971c8e1d264e512fc6849eaa6d061427d7217c589b68b5045ed8743179a1dfa2` |
| `research/experiments/xcii772/report.json` | deterministic derived report JSON | 77,193 | `8b56650be8b4bc21024cd0681d7567ad1c9e911a8e3afdf792197011f36a809f` |
| `research/experiments/xcii772/report.md` | deterministic human-readable report | 21,150 | `2e198a1f25886f7053e9f8c5fbb1a03cd236136524ae3e9893b7545607bf20aa` |

No `src/**`, `Cargo.toml`/`Cargo.lock`, `research/sealed/**`,
`research/axis-a/coverage.csv`, `answer-self-containment*`, historical
receipts/experiments, answer/ledger files, `README.md`, `SOUNDNESS.md`,
`TODO.md`, or any human proof path changed.

## 8. Tooling and tests (actual outputs)

```text
$ python3 -m unittest tests.test_sampled_mutation tests.test_mutation_harness -v
...
Ran 28 tests in 3.589s

OK
```

The 13 new tests cover: deterministic sample bytes and population/exclusion
coverage; pending-repair exclusion; modulus constants matching cited committed
sources; refusal of proof paths before any read; statement mutant generation
and binding refusal on all 48 rows; spec derivation and honest x86/ARM model
refusals; instruction kill/survivor recording; score accounting excluding
blocked rows; committed aggregate and survivor-ledger completeness; report
JSON/Markdown determinism with no stored timings; evidence blob sizes < 8 MiB;
and CLI `--check` determinism plus tamper detection. Existing
`tests.test_mutation_harness` remained green (15 tests; cmul dev mutant count
still 100 and scores unchanged).

## 9. Verification commands and outputs

Start/end repository state:

```text
$ git --no-optional-locks status --short --branch
## staging...origin/staging [ahead 307]
 M tools/mutation_harness.py
?? research/experiments/xcii772/
?? tests/test_sampled_mutation.py
?? tools/sampled_mutation.py
```

Sample determinism (two selector runs and committed sample):

```text
$ python3 tools/sampled_mutation.py sample --out .bench/xcii772/sample_a.json
$ python3 tools/sampled_mutation.py sample --out .bench/xcii772/sample_b.json
$ cmp .bench/xcii772/sample_a.json .bench/xcii772/sample_b.json && echo "sample_a == sample_b (cmp rc=0)"
sample_a == sample_b (cmp rc=0)
$ cmp .bench/xcii772/sample_a.json research/experiments/xcii772/sample.json && echo "sample_a == committed sample.json (cmp rc=0)"
sample_a == committed sample.json (cmp rc=0)
$ sha256sum .bench/xcii772/sample_a.json .bench/xcii772/sample_b.json research/experiments/xcii772/sample.json
91f32f66f565585ea64ca2cf744b64d39ed2a69f136b145572e043ac93ccf46d  .bench/xcii772/sample_a.json
91f32f66f565585ea64ca2cf744b64d39ed2a69f136b145572e043ac93ccf46d  .bench/xcii772/sample_b.json
91f32f66f565585ea64ca2cf744b64d39ed2a69f136b145572e043ac93ccf46d  research/experiments/xcii772/sample.json
```

Report/evidence `--check` run twice (byte-identical):

```text
$ python3 tools/sampled_mutation.py run --out-dir research/experiments/xcii772 --work-dir .bench/xcii772/work --check
sampled_mutation: run check OK sample=48 instruction=293/309 statement=96/96
$ python3 tools/sampled_mutation.py run --out-dir research/experiments/xcii772 --work-dir .bench/xcii772/work --check
sampled_mutation: run check OK sample=48 instruction=293/309 statement=96/96
$ python3 tools/sampled_mutation.py sample --check research/experiments/xcii772/sample.json
sampled_mutation: sample check OK rows=48 population=246 strata=35
```

Key derived checks:

```text
$ python3 tools/template_provenance.py --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=279 rows_matched=108 tags=ok schema=ok records=ok census=ok
$ python3 tools/attempt_budget.py table --check
attempt_budget_table: check=ok rows=20 attempts=19 closes=5 json=research/axis-a/kernel-attempt-budget-table.json md=research/axis-a/kernel-attempt-budget-table.md
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Proof access and exposure log:

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 3,
      "entries_all_locked": null,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Evidence blob size check (all < 8,388,608 bytes):

```text
$ wc -c research/experiments/xcii772/sample.json research/experiments/xcii772/results.json research/experiments/xcii772/report.json research/experiments/xcii772/report.md
  93572 research/experiments/xcii772/sample.json
1032623 research/experiments/xcii772/results.json
  77193 research/experiments/xcii772/report.json
  21150 research/experiments/xcii772/report.md
```

Resource check before/after (no heavy process started; tool is stdlib Python,
one process at a time, no cap needed because no HOL/cargo/compilation sweep):

```text
$ free -g | head -2
               total        used        free      shared  buff/cache   available
Mem:             125          52           9           1          62          72
$ df -h . | tail -1
/dev/nvme0n1p1  1.3T  1.2T   89G  93% /mnt/1tb_kingston
```

## 10. Bounded literature / prior-art check

Local prior-art receipts were read: `research/receipts/xcii464-register-mutations.md`
(emission-level register mutation of `bignum_madd`, 50 variants), 
`research/receipts/xcii747-mutation-harness.md` (single private cmul row, 100
instruction mutants + 2 statement mutants), and
`research/receipts/xcii771-mutation-survivors-kernel.md` (nine cmul survivors
settled through the kernel). One public reference was fetched directly (no
private data uploaded): `https://en.wikipedia.org/wiki/Mutation_testing`
(retrieved page oldid `1390760576`). Exact quotes used for the concepts
"mutation score" and "equivalent mutants":

> "compute the mutation score, the mutation score is the number of mutants killed / total number of mutants."

> "However, there are cases where it is not possible to find a test case that could kill this mutant. The resulting program is behaviorally equivalent to the original one. Such mutants are called equivalent mutants."

> "Equivalent mutants detection is one of the biggest obstacles to practical usage of mutation testing."

This is a bounded prior-art note only; it does not enter any empirical
calculation or claim.

## 11. Honest limits and follow-up

- The instruction oracle is the existing bounded straight-line ARM concrete
  model (`tools/concrete_counterexample.py`); it is not a proof, not a full ISA
  model, and its bounded input schedule can miss counterexamples.
- x86 rows are refused for instruction mutation because the concrete model is
  ARM-only; 15 sampled ARM rows are refused with exact parser/model reasons
  (`ldrb`, `lsl`, `bcs`, `extr`, `umull`, `cbz`, `cset`, `csetm`, `mvn`,
  `malformed-memory`). They remain blockers, not kills.
- Statement mutants were checked by committed SHA-256 binding and the binding
  lookup script only; they were not parsed by HOL Light and no kernel check was
  run. Statement refusal is a binding refusal, not a proof-difficulty claim.
- No kernel, emission, or sealed-capture command was run for this sample; no
  attempt-budget ledger was needed. The derived `attempt_budget` and
  `template_provenance` checks are unchanged and green.
- The 16 instruction survivors are retained as explicit defect-ledger entries
  with structural candidate-equivalence analyses; four of the entries are
  marked "not machine-proved". None is hidden or counted as a kill.
- Orchestrator follow-up: verify the tree, then commit/push the allowed files
  and run any repository-wide derived refresh/tests required by the release
  workflow; this subagent stopped before commit/push as instructed.
