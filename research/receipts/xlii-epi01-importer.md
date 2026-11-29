# XLII — EPI.01: the deterministic, idempotent receipt importer

- **Date:** 2026-11-29
- **Branch:** `staging`
- **Scope:** `src/episteme/import.rs`, `src/bin/episteme_import.rs`,
  `tests/episteme_import.rs`, `research/evidence/historical.json`.
  Research infrastructure only: not on the native verdict path, no kernel, checker,
  evaluator, axiom or sealed-data change.
- **Result:** **10 experiments imported, 1 declared-but-unmeasured target reported unresolved,
  13 tests green, and a second pass appends nothing and moves no digest** (`head` and the archive
  SHA-256 are identical before and after).

## 1. What the importer guarantees

Every imported fact is one of four kinds, and the kind is recoverable from the store because it is
the observation's source prefix:

| status | source prefix | meaning |
|---|---|---|
| `VerifiedAgainstArtifact` | `artifact:` | a structured JSON receipt carries the number; the importer re-read it at a dotted pointer |
| `ReportedByReceipt` | `receipt:` | the Markdown receipt states it at a checked anchor (the anchor and the number must be on the same line) |
| `Reconstructed` | kind `DerivedMeasurement` | recomputed by the importer over identified observations |
| `Unresolved` | — | the evidence could not be read; the record is **not** appended |

Two rules have teeth:

1. **A reported number is never upgraded to a verified one.** Only the JSON receipt
   (`xxxiv-2x2.json`) yields `VerifiedAgainstArtifact`.
2. **A derived number is never typed in.** It is computed with `Quantity::difference` / `sum` /
   `ratio_of` over the identified inputs, and the pass refuses the record if the recomputation
   disagrees with the number the receipt states. This is the check that would have caught the earlier
   wrong savings interval.

## 2. The corpus (negatives first)

| # | experiment | verdict | record status |
|---:|---|---|---|
| 1 | `exp/sub/early-borrow-alone` | `HypothesisDisconfirmed` | Reconstructed |
| 2 | `exp/l7/library-diet` | `HypothesisDisconfirmed` | ReportedByReceipt |
| 3 | `exp/frame/deferred-merge` | `Regression` | Reconstructed |
| 4 | `exp/liveness/trailing-ret` | `Regression` | Reconstructed |
| 5 | `exp/fallback/p384-p521-crash` | `ResourceExhaustion` | ReportedByReceipt |
| 6 | `exp/accounting/2x2-distinction` | `HypothesisDisconfirmed` | Reconstructed (4 inputs verified) |
| 7 | `exp/sub/direct-residue` | `Accepted` | Reconstructed |
| 8 | `exp/sub/borrow-certificate-probe` | `Accepted` | Reconstructed |
| 9 | `exp/sub/borrow-certificate-shipped` | `Accepted` | Reconstructed |
| 10 | `exp/axis-a/official-36` | `Accepted` | Reconstructed (inputs reported) |
| — | `exp/axis-a/solver-free-rerun` | — | **Unresolved**: `not yet measured: the solver-free official rerun is XLI.3.2` |

Recomputed values (all verified by `EvidenceStore::verify_derivation`, and recomputed again after a
JSON round trip):

| observation | derivation | value |
|---|---|---:|
| `obs/sub/early-borrow/strict-saving` | 4,138,534 − 3,970,612 | 167,922 |
| `obs/frame/deferred/total-delta` | 2,457,097 − 2,380,410 | 76,687 |
| `obs/frame/deferred/finalise-delta` | 409,555 − 142,511 | 267,044 |
| `obs/sub/direct-residue/margin` | 938,444 − 938,432 | 12 |
| `obs/sub/lemma/total` | 5,432 + 253 + 80 + 1,930 | 7,695 |
| `obs/sub/borrow-shipped/task-plus-lemmas` | 683,597 + 7,695 | **691,292** |

## 3. The two savings inside the probe are different numbers

The probe's task saving is **255,146** (938,444 → 683,298) and its characterisation saving is
**254,847** (258,897 → 4,050). Both are imported; neither is used to stand for the other. The shipped
line is 254,847 (938,444 → 683,597), because shipping costs 299 more than the probe.

## 4. Verification (verbatim)

```
$ cargo test --offline --test episteme_import
running 13 tests
test a_missing_corpus_is_unresolved_and_appends_nothing ... ok
test the_corpus_paths_exist_where_the_importer_expects_them ... ok
test an_absent_receipt_is_unresolved_not_a_zero ... ok
test a_different_record_under_the_same_identity_is_a_conflict ... ok
test every_declared_experiment_is_imported_except_the_unmeasured_target ... ok
test the_axis_a_record_carries_the_in_sample_scope ... ok
test artifact_numbers_are_verified_and_receipt_numbers_are_only_reported ... ok
test negatives_are_imported_first ... ok
test the_lemma_sum_is_the_sum_of_the_four_measured_lemmas ... ok
test a_second_import_appends_nothing_and_moves_no_digest ... ok
test derived_values_are_recomputed_and_verified ... ok
test the_store_round_trips_with_every_derivation_intact ... ok
test a_changed_number_is_unresolved_and_the_store_is_untouched ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

First materialisation:

```
$ cargo run --offline --quiet --bin episteme_import -- . research/evidence/historical.json
IMPORT Reconstructed appended exp/sub/early-borrow-alone
IMPORT ReportedByReceipt appended exp/l7/library-diet
IMPORT Reconstructed appended exp/frame/deferred-merge
IMPORT Reconstructed appended exp/liveness/trailing-ret
IMPORT ReportedByReceipt appended exp/fallback/p384-p521-crash
IMPORT Reconstructed appended exp/accounting/2x2-distinction
IMPORT Reconstructed appended exp/sub/direct-residue
IMPORT Reconstructed appended exp/sub/borrow-certificate-probe
IMPORT Reconstructed appended exp/sub/borrow-certificate-shipped
IMPORT Reconstructed appended exp/axis-a/official-36
IMPORT Unresolved skipped exp/axis-a/solver-free-rerun
IMPORT_REASON exp/axis-a/solver-free-rerun not yet measured: the solver-free official rerun is XLI.3.2
EPI_IMPORT_OK records=10 appended=10 unresolved=1 head=7e497d4344df129dee4800ae883fa3cd81fcfca7f8c19f926227afbb7c39e471 archive=research/evidence/historical.json
```

Second pass over the same corpus (`appended=0`, identical head):

```
IMPORT Reconstructed existing exp/sub/early-borrow-alone
...
IMPORT Unresolved skipped exp/axis-a/solver-free-rerun
EPI_IMPORT_OK records=10 appended=0 unresolved=1 head=7e497d4344df129dee4800ae883fa3cd81fcfca7f8c19f926227afbb7c39e471 archive=research/evidence/historical.json
```

Archive SHA-256, identical on both passes:

```
fa129bd0453fcd27d8db13f0e7331eea72c5b0a58850939dd1ef2c764b70e301  research/evidence/historical.json
```

## 5. Failure behaviour is tested, not asserted

- **Missing corpus:** every plan is `Unresolved`, the store is empty, and no zero is invented.
- **Missing single receipt:** only the JSON-backed record is imported; no fabricated zero appears.
- **Changed anchored number:** that plan becomes `Unresolved`; the record already in the store is
  untouched and the journal head does not move. Nothing is silently rewritten.
- **A different record under the same identity:** `ImportError::Conflict`; the conflicting store keeps
  exactly its one record. A correction must be an explicit supersession.

## 6. Correction appended to the provenance record (`XLI.0.2`)

`xli-provenance.md` says "None mentions 64". That is **not accurate as written**: `SUB_CHAIN_FLAG`'s
statement contains `2 EXP (64 * LENGTH xs)` and its type is `int64 list`. The correct claim is:

- **chain-length independent** — no `64 * LENGTH`, no `4`, `19`, `256` or `p_25519` as a *length*;
  the weight is symbolic;
- **not yet limb-width independent** — the words are `int64` and the radix is the literal 64.

The TODO now carries this as `XLI.0.2`; `xli-provenance.md` has an appended correction section.

## 7. Not established

- No proof was rebuilt for this receipt. Every number is the one its named receipt states, and the
  derived values are recomputed from those.
- The transitive dependency closure of the borrow tactic is still unmeasured (`XLI.0.3`): the four
  lemmas are charged, and that is the only closure claim made.
- EPI.01 is a research archive. It has not yet been shown to reduce research effort; that is `XL.3` /
  `XLI.6.5.2`, measured on the addition experiment.

## 8. Full suite on the same tree

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline
```
rc=0; **445 tests passed, 0 failed** across 47 targets and the doc-tests.

```
cap.sh: group=503714 rc=0 sampled_group_peak_rss_kb=3794544 max_process_vmhwm_kb=858196
```

No answer fixture, receipt pin or freeze manifest moved: `tools/bridge.ml`, `src/tools/emit.rs`,
`tools/csat_lib.ml` and the native checker are untouched by this change.

## 9. Update appended 2026-11-29 (append-only; nothing above is edited)

After `EPI.03` (mechanisms in the same graph) and the addition profile (`xlvi`), the corpus is
**11 experiments + 2 mechanisms**, and the archive head moved:

```
EPI_IMPORT_OK records=11 mechanisms=2 appended=0 mechanisms_appended=0 unresolved=1 head=00ea052f71bfd836513ec328f73a1f2822563680bc85ffc9c53b6e081eec0237 archive=research/evidence/historical.json
sha256 6791db1f171a5bec881d526c1e6b97b4c984c50d22a8bd2216e60f49872827cc  research/evidence/historical.json
```

The additional record is `exp/add/human-per-call`. Its reconstruction is what exposed
`427,124 + 62,568 = 489,692 ≠ 490,962` and produced the 1,270 residual (`xlvi` §1). The earlier
figures in §2–§4 remain the record of that commit; they are not rewritten.
