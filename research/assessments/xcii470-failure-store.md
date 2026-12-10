# XCII.470 — content-addressed failure-evidence store (P0.3.A / T11.86.3.1)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, `HEAD 9615203` at the start of the item.
- **Task:** P0.3.A / T11.86.3.1. Implement a standalone, development-only,
  content-addressed failure-evidence store over the **actual committed
  failures**, with typed outcomes, causal links and negative-knowledge
  authority. Leave the edits for orchestrator review.
- **Status:** development tool, tests and committed records only. **No new
  proof, no emitter run, no kernel/HOL run, no sealed adjudication, no network,
  no cargo.** The replay commands quoted from receipts were not executed.
- **Working tree:** edits are uncommitted; nothing was committed, pushed or
  tagged.

## 1. Boundary

New files:

| Path | Purpose |
|---|---|
| `dev/failure_store/store.py` | Standard-library store: canonical JSON addressing, append-only records, index, links, negative knowledge, CLI. |
| `dev/failure_store/README.md` | Development-only boundary, schema, edge semantics, commands. |
| `dev/test_failure_store.py` | 15 `unittest` tests, no cargo/HOL/network. |
| `research/failures/events/*.json` | 8 content-addressed failure observations. |
| `research/failures/diagnoses/*.json` | 9 appended diagnoses. |
| `research/failures/links/*.json` | 6 causal/structural edges. |
| `research/failures/negative/*.json` | 3 empirical negative-knowledge entries. |
| `research/failures/index.json` | Deterministic derived view. |
| `research/assessments/xcii470-failure-store.md` | This assessment. |

Nothing under `src/**`, `Cargo.toml`, `TODO.md`, the top-level `README.md`,
`CLAIMS.md`, or any proof/evidence/frozen file was changed. The store is not
imported by the library, checker, compiler, emitter or public API and is not
wired into scheduling.

## 2. Method

### 2.1 Reading the actual failures

The store was seeded from committed material only:

| Source | Use |
|---|---|
| `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json` | x86 strict-admission refusal (`no-audited-answer-identity`). |
| `research/receipts/xcii455-modular-close.md` | n25519 modular residual and `REDUCE_STEP_ARITH`; kernel-checked dependencies; replay. |
| `research/receipts/xcii456-cmadd-tail-channel.md` | memory-destination blanket refusal and the stored-limb tail channel. |
| `research/receipts/xcii457-cmadd-sequential.md` | sequential-phase assembly established; no answer. |
| `research/receipts/xcii460-sibling-transfer.md` §13–14 | variant-A tactic exception / exit conservation; invariant-window order correction; sealed run withheld. |
| `research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json` | Successful **control** (`status=checked`); not ingested as a failure. |

`src/tools/failure.rs`, `research/assessments/xcii467-rust-checker-tcb.md` and
`research/receipts/xcii462-failure-ir.md` were read for vocabulary only. The
Rust module was not modified or imported.

### 2.2 Addressing and storage

A record body is canonically serialised with sorted keys, no whitespace, UTF-8.
The id is the SHA-256 of those bytes; the file is `<id>.json` and contains
exactly those bytes. There is no `id` field in the file, so
`sha256(file_bytes) == file_stem`. Loading adds the derived `id`.

Records are written with `O_EXCL`; identical re-ingestion is a no-op and a
differing file at an existing address is refused. Diagnoses are separate
appended records with a relation (`confirms`, `corrects`, `supersedes`) and an
explicit `supersedes` target; the observation is never edited.

Source digests are **recomputed** from the working tree by `seed_real` and
rechecked by `verify`. Digests for git-ignored `.bench` artifacts are parsed
from the receipts, never typed.

### 2.3 Typed outcomes and epistemic discipline

The eight outcomes are `residual`, `missing_premise`, `counterexample`,
`representation_mismatch`, `unsupported_semantics`, `resource_exhausted`,
`backend_exception`, `policy_refusal`. Each maps to a failure kind and exactly
one epistemic category:

- `logical_invalidity` is true **only** for a counterexample whose validation
  names both a checker and a domain;
- `missing_premise` and an unvalidated counterexample are `insufficient-evidence`;
- `unsupported_semantics` is `unsupported-functionality`;
- `resource_exhausted` is `exhausted-resources`;
- `backend_exception` is `implementation-fault`;
- `policy_refusal` is `policy-refusal`;
- `residual` and `representation_mismatch` are `typed-residual`.

A write is refused if the declared category or `logical_invalidity` disagrees
with the typed classification. A timeout, a missing artifact, a backend
exception or a policy refusal cannot be stored as a false theorem.

### 2.4 Real events

| # | Event id (prefix) | Attempt | Outcome | Epistemic category |
|---|---|---|---|---|
| 1 | `05e23172d22c` | `x86.bignum_madd/…/strict-admission` | `policy_refusal` (`no-audited-answer-identity`) | `policy-refusal` |
| 2 | `90ad1a7542b5` | `x86.bignum_madd_n25519/…/close` | `residual` (`modular-reduction-of-product-plus-addend`) | `typed-residual` |
| 3 | `fec891158671` | `x86.bignum_madd_n25519/…/close-refined` | `residual` (`REDUCE_STEP_ARITH`) | `typed-residual` |
| 4 | `2f147c56a505` | `x86.bignum_cmadd/…/lift-before-xcii456` | `unsupported_semantics` (memory destination) | `unsupported-functionality` |
| 5 | `0de24003b469` | `x86.bignum_cmadd/…/close-after-xcii456` | `residual` (sequential assembly) | `typed-residual` |
| 6 | `742c3fc71843` | `x86.bignum_cmadd/…/close-after-xcii457` | `residual` (kernel instantiation) | `typed-residual` |
| 7 | `317fe20b63c4` | `x86.bignum_madd/…/variantA-sealed-11G` | `backend_exception` (`EXIT_CONSERVATION_UNCLOSED`, `Failure("hd")`) | `implementation-fault` |
| 8 | `b893cbf384ff` | `x86.bignum_madd/…/variantA-sealed-after-order-fix` | `resource_exhausted` (run withheld) | `exhausted-resources` |

Event 1 is a policy/assurance refusal, not a theorem falsehood. Events 2–6 are
typed residuals with no answer and therefore no kernel verdict. Event 7 is a
kernel tactic exception, not a refutation; its `observation` records
`kernel_verdict: "absent"`. Event 8 records the resource gate that withheld the
sealed run after the order fix, and also records `kernel_verdict: "absent"`.

### 2.5 Links

| From → To | Kind | Status | Evidence |
|---|---|---|---|
| `90ad1a7542b5` → `fec891158671` | `refines` | established | xcii455 §5 |
| `2f147c56a505` → `0de24003b469` | `resolved_by` | established | xcii456 §1.1/§4.3 |
| `0de24003b469` → `742c3fc71843` | `resolved_by` | established | xcii457 §2.3 |
| `742c3fc71843` → `0de24003b469` | `depends_on` | established | xcii457 composes the stored-limb channel |
| `317fe20b63c4` → `b893cbf384ff` | `resolved_by` | **hypothesis** | xcii460 §14.1 fix + passing test; **no kernel run** |
| `b893cbf384ff` → `317fe20b63c4` | `caused_by` | **hypothesis** | xcii460 §14 is the follow-up task |

The two hypotheses are deliberately not promoted: the variant-A order fix is
present and its regression test passes, but the sealed kernel run was withheld,
so the resolution is not independently established.

### 2.6 Diagnoses

Nine appended diagnoses; each names its observation and never edits it. The
variant-A observation has two: an initial `implementation_defect` reading
(§13) and a `representation_mismatch` reading that `supersedes` it (§14: the
stability indices were already correct; the accumulator-window order was the
blocker). The supersession target is a diagnosis of the same event; an orphan
correction is refused.

### 2.7 Negative knowledge

Three entries, **all** `empirical_strategy_failure`, **zero**
`certified_impossibility`:

| Domain | Weight | `may_exclude` |
|---|---|---|
| x86 typed lift: memory destination without a typed stored-limb address | 1 | false |
| x86 madd answer path: nested-only phase assembly | 1 | false |
| positional invariant renderer: register-token iteration order | 2 | false |

A certified impossibility is refused unless it carries evidence and points at a
stored counterexample validated by a named checker in a named domain. No such
counterexample exists in the ingested material, so no certified impossibility
is created.

### 2.8 Replay honesty

No record says `replayed`.

- The x86 refusal is `artifact-retained`: `refusal.json` is the observation.
- The n25519 and cmadd events are `command-recorded-not-run`: the exact emitter
  commands and `.bench` digests are parsed from xcii455 §7, xcii456 §4.3 and
  xcii457 §2.3, but were not re-run here.
- The n25519 refined record names `python3 tools/n25519_reduce_replay.py`,
  whose scope is the arithmetic function, not the failure observation or a
  theorem.
- The memory-destination refusal is `not-recorded` with a reason: the pre-fix
  lift was removed and no runnable revision or command is retained.
- The post-order-fix record is `not-recorded` with a reason: the sealed run was
  withheld, so there is no observation to replay.

## 3. Commands and verbatim output

All commands ran in `/mnt/1tb_kingston/Tekmerion`. They are standard-library
Python and need no cap; no allocating build was started.

### 3.1 Compile

```
$ python3 -m py_compile dev/failure_store/store.py
rc=0
```

### 3.2 Tests

```
$ python3 -m unittest dev/test_failure_store.py -v
test_real_epistemic_discipline (dev.test_failure_store.RealFailureStoreTest.test_real_epistemic_discipline) ... ok
test_real_records_are_reproducible_and_content_addressed (dev.test_failure_store.RealFailureStoreTest.test_real_records_are_reproducible_and_content_addressed) ... ok
test_the_five_real_failure_stories (dev.test_failure_store.RealFailureStoreTest.test_the_five_real_failure_stories) ... ok
test_verify_is_clean (dev.test_failure_store.RealFailureStoreTest.test_verify_is_clean) ... ok
test_a_resource_limit_or_policy_gate_is_never_a_false_theorem (dev.test_failure_store.SyntheticStoreTest.test_a_resource_limit_or_policy_gate_is_never_a_false_theorem) ... ok
test_all_edge_kinds_and_status_discipline (dev.test_failure_store.SyntheticStoreTest.test_all_edge_kinds_and_status_discipline) ... ok
test_all_eight_outcomes_classify_conservatively (dev.test_failure_store.SyntheticStoreTest.test_all_eight_outcomes_classify_conservatively) ... ok
test_append_only_refuses_to_overwrite_an_address (dev.test_failure_store.SyntheticStoreTest.test_append_only_refuses_to_overwrite_an_address) ... ok
test_canonical_json_and_address_are_deterministic (dev.test_failure_store.SyntheticStoreTest.test_canonical_json_and_address_are_deterministic) ... ok
test_certified_impossibility_needs_a_validated_refutation (dev.test_failure_store.SyntheticStoreTest.test_certified_impossibility_needs_a_validated_refutation) ... ok
test_diagnoses_are_appended_and_supersession_is_checked (dev.test_failure_store.SyntheticStoreTest.test_diagnoses_are_appended_and_supersession_is_checked) ... ok
test_duplicate_ingestion_is_a_noop (dev.test_failure_store.SyntheticStoreTest.test_duplicate_ingestion_is_a_noop) ... ok
test_empirical_failure_only_schedules (dev.test_failure_store.SyntheticStoreTest.test_empirical_failure_only_schedules) ... ok
test_record_file_name_is_the_content_address (dev.test_failure_store.SyntheticStoreTest.test_record_file_name_is_the_content_address) ... ok
test_unknown_outcome_is_refused (dev.test_failure_store.SyntheticStoreTest.test_unknown_outcome_is_refused) ... ok

----------------------------------------------------------------------
Ran 15 tests in 0.081s

OK
```

### 3.3 Verification

```
$ python3 dev/failure_store/store.py verify
events=8 diagnoses=9 links=6 negative=3 certified_impossibilities=0 logical_refutations=0
ok
```

### 3.4 Listing

```
$ python3 dev/failure_store/store.py list
05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc  policy_refusal         policy-refusal             strict admission of a sealed observation for x86.bignum_madd.BIGNUM_MADD_CORRECT
0de24003b469fc87ff074c9fd9da3b2cc4b9e8616678a43787ddbc8ff4d75256  residual               typed-residual             sequential assembly of the principal transition with the stored-limb tail
2f147c56a505cd0ce41c5122e29678d368bc9c9471a8435661ff0c56fffb4c83  unsupported_semantics  unsupported-functionality  carry recurrence over a memory destination in the x86 typed lift
317fe20b63c467839e3ca8013d21d1434dcc20007fc45c9d770c58c7b06ac5b6  backend_exception      implementation-fault       sealed adjudication of the renamed variant-A bignum_madd answer
742c3fc71843f9854dbc4860064cf31565e4f127a512c6ce5ffe02f490b9246e  residual               typed-residual             kernel instantiation of the assembled cmadd phase recurrences
90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d  residual               typed-residual             structural close of NatMulAddMod (a*b+c) MOD n_25519
b893cbf384ffe15e1f81d65a283864b9102e9bbcc61e3330c4044377fc15dd9a  resource_exhausted     exhausted-resources        sealed adjudication after the invariant-window order fix
fec891158671822410fc3e29a3e5264b8d6dd870a72e42ff2a22da74e4aaad69  residual               typed-residual             per-round conditional modular-reduction lemma REDUCE_STEP_ARITH
```

### 3.5 `show` one real id

```
$ python3 dev/failure_store/store.py show 05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc
id=05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc
{
  "attempt": "x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission",
  "backend": "sealed_capture strict-admission / adjudicate",
  "before": {
    "state": "no audited answer identity is available to the strict-admission gate; the observation is null",
    "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
  },
  "context": "x86; task x86.bignum_madd.BIGNUM_MADD_CORRECT; sealed-capture strict-admission gate",
  "cost": {
    "memory_bytes": null,
    "note": "not recorded in refusal.json",
    "steps": null,
    "wall_millis": null
  },
  "dependencies": [
    {
      "description": "strict admission requires an answer identity that the audit accepts",
      "obligation": "audited answer identity"
    }
  ],
  "epistemic": {
    "category": "policy-refusal",
    "logical_invalidity": false,
    "note": "a policy refusal withholds assurance; it is not a false theorem. The arm madd observation is a checked control and is not ingested as a failure."
  },
  "id": "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc",
  "obligation": "strict admission of a sealed observation for x86.bignum_madd.BIGNUM_MADD_CORRECT",
  "observation": {
    "observation": null,
    "reason": "no-audited-answer-identity",
    "status": "refused",
    "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
  },
  "operation": {
    "detail": "admit a sealed observation only when its answer identity is audited",
    "name": "strict-admission"
  },
  "outcome": {
    "detail": "the gate refused before any observation; refusal.json records status=refused and observation=null",
    "type": "policy_refusal",
    "violation": "no-audited-answer-identity"
  },
  "parent": null,
  "provenance": [
    {
      "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
      "role": "observation",
      "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063"
    }
  ],
  "record_class": "observation",
  "recorded_at": "2026-12-10",
  "replay": {
    "artifacts": [
      {
        "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
        "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063"
      }
    ],
    "note": "refusal.json is itself the retained observation; no kernel run, theorem or verdict is implied",
    "status": "artifact-retained"
  },
  "retention": {
    "artifact": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
    "tier": "structured"
  },
  "schema": "tekmerion-failure-event/v1"
}

diagnoses=1
[
  {
    "confidence": "high",
    "evidence": [
      {
        "detail": "status=refused, reason=no-audited-answer-identity",
        "source": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json"
      }
    ],
    "id": "b54cc5b3668060d7974101eee8aa4e2aa371211c4eccf883ce45bb313192875b",
    "kind": "assurance_refusal",
    "of": "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc",
    "rationale": "the observation is a strict-admission policy refusal; the reason string is the whole finding and no mathematical claim follows",
    "record_class": "diagnosis",
    "relation": "confirms",
    "schema": "tekmerion-failure-diagnosis/v1",
    "supersedes": null
  }
]

links=0
[]

negative_knowledge=0
[]
```

### 3.6 Graph

```
$ python3 dev/failure_store/store.py graph
0de24003b469 --resolved_by[established]--> 742c3fc71843  (from is resolved by to)
2f147c56a505 --resolved_by[established]--> 0de24003b469  (from is resolved by to)
317fe20b63c4 --resolved_by[hypothesis]--> b893cbf384ff  (from is resolved by to)
742c3fc71843 --depends_on[established]--> 0de24003b469  (from depends on to)
90ad1a7542b5 --refines[established]--> fec891158671  (from is refined to to (to is the smaller residual or record))
b893cbf384ff --caused_by[hypothesis]--> 317fe20b63c4  (from was caused by to)

links=6 established=4 hypothesis=2
```

### 3.7 Negative knowledge

```
$ python3 dev/failure_store/store.py negative
262769c80dee  empirical_strategy_failure   may_exclude=false weight=1  x86 typed lift: memory destination without a typed stored-limb address
             a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence
921527240234  empirical_strategy_failure   may_exclude=false weight=1  x86 madd answer path: nested-only phase assembly
             requiring a nested phase pair leaves disjoint sequential phases unassembled in the madd answer path
9e95b3d62d76  empirical_strategy_failure   may_exclude=false weight=2  positional invariant renderer: register-token iteration order
             register-token order is not significance order for a renamed accumulator window

certified_impossibilities=0 empirical_strategy_failures=3
```

### 3.8 Receipt lint

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

### 3.9 Working tree

```
$ git status --short
?? dev/failure_store/
?? dev/test_failure_store.py
?? research/failures/
```

## 4. What is demonstrated

- Content addressing is deterministic and verified: every event's file name is
  the SHA-256 of its canonical bytes, and every source digest is recomputed
  from the working tree. Re-seeding adds zero and duplicates 26.
- Duplicate ingestion is a no-op and append-only behaviour is enforced: a
  tampered record cannot be overwritten, and `verify` reports the mismatch.
- All eight typed outcomes are accepted and classified according to their
  evidence; `logical_invalidity` is refused for anything but a validated
  counterexample.
- All nine edge kinds are supported; established edges require evidence;
  hypotheses are preserved; duplicate edges and dangling endpoints are refused.
- Diagnoses are appended, supersession is checked, and the observation is
  unchanged.
- Negative knowledge is empirical-only in the real store; `may_exclude` is
  false for every entry and the certified count is zero.
- The five requested failure stories are encoded with their actual links:
  - policy refusal (x86 strict admission);
  - n25519 coarse residual `refines` → `REDUCE_STEP_ARITH`;
  - cmadd memory-destination refusal `resolved_by` the stored-limb channel;
  - cmadd sequential gap `resolved_by` the xcii457 assembly, with no kernel
    verdict;
  - variant-A tactic exception linked to the §14 order fix, with the link kept
    as a hypothesis and the kernel verdict explicitly absent.
- The successful ARM observation is `checked` and is not ingested as a failure.

## 5. What is not demonstrated, and is not claimed

- **No theorem is proved or refuted.** No answer was emitted, no sealed
  adjudication was run, and no kernel/HOL process was started for this item.
- **No failure was invented.** Every event cites a committed receipt or
  observation, and every digest is recomputed or parsed from that source.
- **No replay is claimed.** The emitter commands were not executed; `.bench`
  inputs are not tracked. The records say so explicitly.
- **No certified impossibility exists.** The variant-A tactic exception is not a
  refutation, the residuals are not refutations, and the cmadd assembly is a
  typed/certificate-level result without a kernel verdict.
- **No production integration.** The store is not imported, not wired into
  scheduling, and does not change any coverage row, claim, proof, evidence or
  frozen file.
- The report of the two hypotheses is deliberate: the §14 order fix is present
  and its regression test passes, but the sealed run was withheld by the
  resource gate, so the resolution of the tactic exception is not established.

## 6. Reproduction

```sh
python3 -m py_compile dev/failure_store/store.py
python3 -m unittest dev/test_failure_store.py -v
python3 dev/failure_store/store.py verify
python3 dev/failure_store/store.py seed-real
python3 dev/failure_store/store.py list
python3 dev/failure_store/store.py show 05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc
python3 dev/failure_store/store.py graph
python3 dev/failure_store/store.py negative
python3 tools/receipt_lint.py
git status --short
```
