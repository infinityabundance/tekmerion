# T11.126.8 — Architectural doctrine and 898/898 integration (P1)

- **Task:** T11.126.8 (P1) — adopt the architectural doctrine, integrate memory
  efficiency with transactions, snapshots, canonicalisation, provenance,
  residual-directed discovery (DSFB) and adjudication, track progress toward the
  non-negotiable 898/898 objective, and fail closed on missing/stale/invalid
  tracked reports.
- **Starting point:** `staging` at `a6e85dfc`; git and publishing are handled by
  the orchestrator.
- **Scope:** architecture/doctrine record, tracked-progress tool and reports,
  focused tests and this receipt. No kernel/HOL proof run was needed. No answer
  text or protected proof path (`.bench/s2n-bignum/*/proofs`,
  `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) was read, listed or modified.
  `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- **Constraints observed:** `research/axis-a/*` generated ledgers/dashboards,
  `research/axis-a/proof-consultations.jsonl`, `TODO.md`, `tools/memory_ledger.py`
  pinned baselines/thresholds, historical receipts/measurements, frozen/sealed
  evidence, pinned attempt-2 answer, `.ots` anchors and proof/bridge code were
  not modified. All committed evidence blobs are far below the 8,388,608 B
  limit.
- **Evidence directory:** `research/receipts/t11_126_8-measurements/`.

## Files added

| File | Role |
|---|---|
| `research/DOCTRINE.md` | Canonical seven-invariant doctrine, nine-multiplier status table, integration map, tracking gates, 898/898 translation, literature |
| `research/decisions/0030-architectural-doctrine-and-898-integration.md` | Adopting decision record |
| `tools/doctrine_progress.py` | Read-only deterministic tracked-progress tool with JSON/Markdown output, validation and fail-closed `--check` mode |
| `tests/test_doctrine_progress.py` | Fixture/integration tests (5 tests) |
| `research/doctrine-progress.json` | Generated compact tracked report |
| `research/doctrine-progress.md` | Generated compact tracked report |
| `research/receipts/t11_126_8-measurements/` | Compact verbatim outputs |
| `research/receipts/t11_126_8-architectural-doctrine.md` | This receipt |

No existing tracked file was edited. Git and publishing remain with the
orchestrator.

## 1. Doctrine summary

The doctrine in `research/DOCTRINE.md` states seven invariants:

- Never compute twice what can be snapshotted.
- Never solve twice what can be canonicalised.
- Never prove individually what can be generalised.
- Never reconstruct what can be incrementally extended.
- Never expand what can be represented compactly.
- Never retain what is mathematically dead.
- Never search blindly where an exact obstruction can guide discovery.

with the operating discipline "fail cheaply, discover efficiently, remember
selectively, verify rigorously". Optimisation may change cost only; admission
continues to require official-evaluator/kernel acceptance, statement/artifact/
dependency binding, self-containment, provenance, and zero human proof
consultation.

The nine multipliers and their honest status (all **prototype** overall; where a
component is source-wired or implemented it is called out explicitly):

| multiplier | status | concrete mechanisms / measured evidence |
|---|---|---|
| snapshots | prototype | `tools/math_state_snapshot.py` (decision 0017 trust fence), `tools/mathematical_transaction.py` StateSnapshot; transaction restore 100/100 zero node delta; benchmark restore 100/100 max abs delta 352 B |
| canonicalisation | prototype | `tools/linear_bound_cert.py`, `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs` canonical certificates; `tools/evidence_store.py` canonical content-addressed manifests; T11.118.11 proof-preserving equivalence recognition open |
| generalisation | prototype | `tools/bridge_fwd_mont.ml` generic bounded carry/linear/CG/binary-force rules; XCII.729 width-generic 52.797x proof speedup; 18/19 branches close, 19th branch blocked on 12 residual binary atoms |
| hash-consing | prototype | `tools/mathematical_transaction.py` weak interner (2,000 insertions, 64 live with cache, 0 after clear), `tools/evidence_store.py` content-addressed chunks (dedup 1,966,080 B / 3.89%), `tools/math_state_snapshot.py` content-addressed objects |
| liveness | prototype (bridge cleanup source-wired; analysis open) | `tools/failed_construction_benchmark.py` live-delta slope 0.000000 B/failure across N=1..10,000; `tools/bridge.ml` T11.126.14 cache 200 -> 64 entries, context 4 -> 0, payload 32,552 -> 10,624 B; `tools/bridge_fwd_mont.ml` attempt cleanup; emitter last-use/pebbling open |
| incremental computation | prototype | `tools/incremental_dsfb.rs` XCII.734 longest fixture 5.777 ms vs 56.017 ms full recompute (9.70x), 3,715 vs 41,132 terms, 124 vs 1,534 reductions, identical certificate digests |
| DSFB | prototype | obstruction scoring/rejection in `tools/incremental_dsfb.rs`, compact obstruction ledger 11,111 occurrences -> 1 record 733 B, `tools/failure_memory.py`, `tools/coverage_frontier.py`; autonomous close/causal advantage not established (`research/16-DSFB-FRONTIER-2026-12.md`) |
| dependency-directed invalidation | prototype | `tools/mathematical_transaction.py` rollback/DAG reclamation (node/byte slopes 0.0), `tools/incremental_dsfb.rs` dependency-directed partial recomputation, `tools/lemma_cache.py`, `dev/failure_store/store.py` |
| memory-aware planning | prototype (taxonomy/gates implemented; planner open) | `tools/memory_ledger.py`, `tools/cap.sh`, `tools/cap_rss.sh`, `tools/mem_policy.py`, decisions 0027/0029; pinned baseline verified 404,275,200 B; overall matched gate fail 1.243496, supplemental runtime-stage pass 1.017844; predictive planner open |

## 2. Tracked metrics (derived from committed sources)

All values below are in `research/doctrine-progress.json` and verified by the
source extraction output in `measurements/source_numbers.out`; no value is
hand-invented.

| area | tracked metric | actual value |
|---|---|---|
| coverage | official accepted / total | 279 / 898 (31.07%) |
| coverage | unsupported; official_failure; superseded | 619; 0; 0 |
| strict admission | self-contained accepted + pending repair | 246 + 33 (12 distinct unbound identifiers, 37 occurrences) |
| clean provenance | post-lock clean-provenance self-contained accepted | 1 (separate from historical and strict headlines; no independent-construction claim) |
| proof exposure | proof-consultations log lines | 0 |
| memory anchor | pinned baseline `peak_cgroup_bytes` | 404,275,200 B, sha256 `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`, verified |
| memory completed | T11.126.12 current witness (checked) | whole capture 333,594,624 B (raw 1.211876x); runtime stage 271,958,016 B |
| memory completed | T11.126.14 dev witness (checked) | whole capture 348,102,656 B (raw 1.161368x); runtime stage 328,368,128 B |
| memory ladder | 5x/10x/25x/50x/100x rungs met | none (best raw 1.211876x; gate-verified pinned reduction false) |
| gates | matched-policy overall gate | fail, ratio 1.243496 (268,271,616 -> 333,594,624 B) |
| gates | supplemental runtime-stage gate | pass, ratio 1.017844 (267,190,272 -> 271,958,016 B) |
| gates | permanent pin comparison | not_comparable (compile policy mismatch) |
| failed construction | post-GC live-delta slope; min/max delta | 0.000000 B/failure (R² 1.000000); 64/64 B over N=1..10,000 |
| failed construction | mixed drop control; mixed retain at N=10,000 | max 96 B, slope 0.000000 B/step; 5,000 theorems / 425,000 tree nodes, 10,800,064 B (2,160.0128 B/theorem) |
| failed construction | restore | 100/100 verified, max abs delta 352 B, mean 0.094795 s |
| transactions | rollback live slopes; obstruction ledger | bytes 0.0, nodes 0.0; 11,111 occurrences -> 1 record 733 B (bound 1,048,576 B) |
| transactions | snapshot isolation; restore | committed unchanged, survived rollback, tx1_sees_tx2 false, tx2_sees_tx1 false, shared base 49/49; 100/100 verified, final/max node delta 0 |
| transactions | commit rejection; bounded cache | 5/5 rejected, committed unchanged; entries 64/64, bytes 5,440/65,536, evictions 1,936, interner live 64 -> 0 |
| transactions | real report ingest | 14 cases, 9 committed, 0 rejected, 22,321 failure events, max abandoned delta 336 B, restore 100/100 |
| compact evidence | receipts store | 32 entries, 50,524,301 -> 2,405,024 B, overall 21.007816x, object 23.761471x, dedup 1,966,080 B, within_commit_limit true |
| compact evidence | huge trace store | 1 entry, 192,182,696 -> 4,183,070 B, overall 45.942979x, within_commit_limit true |
| blockers | forward-Montgomery branch | entry 19, done 18, 12 residual binary atoms (limit 4), checked false, rc 5, peak cgroup 1,233,027,072 B, max marker live 779,881,472 B |
| blockers | sub-gigabyte completed-proof target | not met: 1,233,027,072 B vs 1 GiB threshold 1,073,741,824 B |

## 3. Commands and verbatim outputs

### 3.1 Tracked report write

```sh
python3 tools/doctrine_progress.py
```

Actual output (`measurements/doctrine_progress_write.out`):

```text
doctrine_progress: wrote research/doctrine-progress.json (45525 bytes), research/doctrine-progress.md (22157 bytes); accepted=279/898 unsupported=619 strict_self_contained=246 pending_repair=33 clean_provenance=1 best_completed_raw_ratio=1.211876x ladder_any_met=False
```

### 3.2 Check mode

```sh
python3 tools/doctrine_progress.py --check
```

Actual output (`measurements/doctrine_progress_check.out`):

```text
doctrine_progress: OK accepted=279/898 unsupported=619 strict_self_contained=246 pending_repair=33 clean_provenance=1 best_completed_raw_ratio=1.211876x ladder_any_met=False
```

### 3.3 Source extraction (numbers used above)

Command: a Python snippet reading the committed JSON summaries directly and
printing the source fields (full output in `measurements/source_numbers.out`):

```text
coverage total/accepted/unsupported/failure/superseded = 898 279 619 0 0
strict self_contained/pending/unbound_distinct/unbound_occ = 246 33 12 37
clean_provenance count/excluded_post_lock = 1 2
pinned baseline peak_cgroup_bytes/sha = 404275200 bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a
t12 current checked/cgroup/runtime = True 333594624 271958016
t14 checked/cgroup/runtime = True 348102656 328368128
t13 overall gate/mode/policy = fail matched_policy_pair matched
t13 runtime gate/mode/policy = pass matched_policy_pair matched
t13 overall peak_cgroup = 268271616 333594624 1.243496 fail
t13 runtime stage = 267190272 271958016 1.017844 pass
failed construction gate/errors/fp unchanged = True 0 1
failed construction slope live_delta = {'intercept': 64.0, 'n': 5, 'r2': 1.0, 'slope': 0.0}
failed construction mixed_drop_control max_delta = 96
failed construction restore verified/total = {'case': 'restore_100', 'total': 100, 'verified': 100}
failed construction restore max_abs_delta = 352
transaction rollback slopes = 0.0 0.0
transaction obstruction occurrences/ledger_bytes/max = 11111 733 733
transaction restore verified/final_delta/max_abs = 100 0 0
transaction commit rejection rejected/expected/unchanged = 5 5 True
transaction cache entries/max/bytes/max/evictions/live_after_clear = 64 64 5440 65536 1936 0
ingest cases/committed/rejected/failure_events/max_abandoned/restore = 14 9 0 22321 336 100
evidence receipts input/stored_total/overall/compression/dedup/within = 50524301 2405024 21.007815722421064 23.761471035294914 1966080 True
evidence huge input/stored_total/overall/within = 192182696 4183070 45.94297872136971 True
target900 bridge entry/done/checked/rc/peak/maxlive = 19 18 False 5 1233027072 779881472
proof_consultations lines = 0
artifact research/doctrine-progress.json 45525 af085ff55cd4417131f08d48ef75bdc4a7699c88c6783e54cb8749769e4ad263
artifact research/doctrine-progress.md 22157 682cedad458a207f92474157dee67fa376f7a9ec0ebfbaa40e8094867226a7d8
```

### 3.4 Focused tests (new)

```sh
python3 -m unittest tests.test_doctrine_progress -v
```

Actual output (`measurements/unittest_doctrine.out`, exit 0):

```text
test_check_detects_stale_missing_and_invalid_reports (tests.test_doctrine_progress.DoctrineProgressTests.test_check_detects_stale_missing_and_invalid_reports) ... ok
test_fixture_write_values_and_read_only_inputs (tests.test_doctrine_progress.DoctrineProgressTests.test_fixture_write_values_and_read_only_inputs) ... ok
test_missing_input_and_nonzero_proof_log_fail_closed (tests.test_doctrine_progress.DoctrineProgressTests.test_missing_input_and_nonzero_proof_log_fail_closed) ... ok
test_real_repo_check_is_green_and_compact (tests.test_doctrine_progress.DoctrineProgressTests.test_real_repo_check_is_green_and_compact) ... ok
test_validate_rejects_missing_fields_and_tampered_ladder (tests.test_doctrine_progress.DoctrineProgressTests.test_validate_rejects_missing_fields_and_tampered_ladder) ... ok

----------------------------------------------------------------------
Ran 5 tests in 0.451s

OK
```

### 3.5 Integrated existing focused tests

```sh
python3 -m unittest tests.test_mathematical_transaction tests.test_failed_construction_benchmark tests.test_evidence_store -v
```

Actual output (`measurements/unittest_integrated.out`, exit 0; summary):

```text
----------------------------------------------------------------------
Ran 40 tests in 0.158s

OK
```

### 3.6 Receipt lint

Command: `python3 tools/receipt_lint.py`

Actual output (`measurements/receipt_lint.out`, exit 0):

```text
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

## 4. Sources and literature

Fetched on 2026-12-20 for this doctrine (design context only; no runtime path
depends on the network):

- M. Willsey et al., "egg: Fast and Extensible Equality Saturation", POPL 2021,
  arXiv:2004.03082, DOI 10.1145/3434304 — <https://arxiv.org/abs/2004.03082>
- "Purely functional data structure", Wikipedia —
  <https://en.wikipedia.org/wiki/Purely_functional_data_structure> (cites
  Okasaki, *Purely Functional Data Structures*, CUP 1998)
- "Hash consing", Wikipedia — <https://en.wikipedia.org/wiki/Hash_consing>
  (weak hash-table sharing; cites Filliâtre & Conchon 2006)
- "Reason maintenance" / truth maintenance system, Wikipedia —
  <https://en.wikipedia.org/wiki/Truth_maintenance_system> (cites Doyle 1979;
  dependency-directed backtracking)
- "Incremental computing", Wikipedia —
  <https://en.wikipedia.org/wiki/Incremental_computing> (cites Acar 2005,
  Hammer et al. 2009)

Previously recorded sources in `research/receipts/t11_126_4-mathematical-transactions.md`
and `research/receipts/t11_126_7-compact-evidence-infrastructure.md` cover
multiversion concurrency control, region-based memory management, weak
references, Git content-addressed objects, FastCDC (USENIX ATC 2016) and SQLite
indexes. Local sources examined: decisions 0017, 0027, 0029; receipts
t11_126_4/.5/.6/.7/.10/.12/.13/.14, XCII.729/.733/.734/.756; `research/16-DSFB-FRONTIER-2026-12.md`.

## 5. Honest limitations and blockers

- The tracked tool is a read-only derivation; it creates no proof, changes no
  coverage/admission cell, and does not itself advance 279/898 or close the
  619 unsupported rows.
- All nine multipliers are honestly marked **prototype** overall. Bridge
  attempt-scoped cache cleanup (T11.126.14) and the memory gate/taxonomy
  infrastructure (decisions 0027/0029) are source-wired/implemented components,
  but full production integration across the corpus is not claimed.
- No memory-ladder rung is met. The completed checked witness runs at
  333,594,624 B and 348,102,656 B give raw ratios 1.211876x and 1.161368x to the
  pinned 404,275,200 B; the permanent-pin gate is `not_comparable` on compile
  policy, so no gate-verified pinned reduction is claimed. The runtime-stage
  pass is supplemental and compares a matched old/current pair (ratio 1.017844),
  not the permanent pin; the overall matched-policy gate still fails at 1.243496.
- The 19th forward-Montgomery branch still stops with 12 residual binary atoms
  (split limit 4), checked=false, rc=5; peak cgroup 1,233,027,072 B exceeds the
  1 GiB sub-gigabyte target 1,073,741,824 B. The 33 pending strict-repair rows
  and 619 unsupported rows remain open.
- Compact evidence stores are measured prototypes under `.bench/` and were not
  migrated in place; historical receipts are immutable and the 8 MiB blob limit
  remains enforced.
- The snapshot and transaction prototypes do not marshal HOL theorem values
  (decision 0017) and are not wired into the production kernel path; no new
  kernel/proof measurement was run for this task.
- Literature citations are design context only; no external claim is imported
  into a repository measurement.

## 6. Evidence index

`research/receipts/t11_126_8-measurements/`:

| File | Bytes | SHA-256 |
|---|---:|---|
| `doctrine_progress_write.out` | 269 | `62594b4ff79aef11b902aff5ee6fc128142f07d84b782af7a6ff9c029a2b314d` |
| `doctrine_progress_check.out` | 174 | `fe1d7e4244ad22d3c773756bb777e4d0f3a9aef992872f82d585175d7ffe5beb` |
| `source_numbers.out` | 2009 | `3821d8b357daccc3b50e537f3357ab63274f3bab1c3aba95fa1aa4076e37e67f` |
| `unittest_doctrine.out` | 902 | `ce2cc956d689e6ced6ba1c3543535b8819f50551d822ee3fd3285c8d74e47a61` |
| `unittest_integrated.out` | 6680 | `1d71b8a5bb00463f62a722369eaac59983d69653db28f7a9ea7d1fadfff364b7` |
| `receipt_lint.out` | 657 | `e5195396efc7f3699c409e27443d4fb311e26130b6a9106d90e7043779833ffc` |

Generated artifacts:

| File | Bytes | SHA-256 |
|---|---:|---|
| `research/doctrine-progress.json` | 45525 | `af085ff55cd4417131f08d48ef75bdc4a7699c88c6783e54cb8749769e4ad263` |
| `research/doctrine-progress.md` | 22157 | `682cedad458a207f92474157dee67fa376f7a9ec0ebfbaa40e8094867226a7d8` |
