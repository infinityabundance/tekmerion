# T11.126.4 — Mathematical transactions as a core architectural primitive

- **Task:** T11.126.4 (P0) — every speculative mathematical construction is a
  transaction: rollback discards expensive intermediate state while retaining
  compact admissible obstruction/knowledge for residual-directed discovery
  (DSFB) and the defeater ledger.
- **Starting point:** `staging` at `51978e08`; git and publishing are handled by
  the orchestrator.
- **Scope:** design/invariants for a mathematical transaction primitive, a
  working Python prototype with tests and measured evidence, integration with
  the existing T11.126.6 failed-construction report, the `dev/failure_store`
  epistemic classification, and the `tools/cap.sh` memory policy, plus a
  minimal source-level retaining-reference cleanup in the OCaml bridge path.
- **Constraints observed:** no answer text, protected proof path,
  `.bench/ml_files` or `.bench/toplevel-thms/*.ml` was read, listed or
  modified; `research/axis-a/proof-consultations.jsonl` remains 0 lines
  (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`);
  pinned, frozen, sealed and historical evidence were not modified; one heavy
  process at a time; heavy runs went through `tools/cap.sh`; all evidence
  blobs are far below 8 MiB.
- **Evidence directory:** `research/receipts/t11_126_4-measurements/` (all
  committed blobs are at most 15,791 bytes).

## Files added or changed

| File | Change |
|---|---|
| `tools/mathematical_transaction.py` | New prototype: persistent DAG, weak interner, transaction-scoped arenas, persistent map snapshots, bounded caches, compact obstruction records/ledger, resource admission and host gate, verified-commit gate, benchmark and T11.126.6 report ingestion CLI. |
| `tests/test_mathematical_transaction.py` | Nine focused tests covering every invariant, the prototype benchmark, the real T11.126.6 report ingestion and the OCaml source-level cleanup. |
| `tools/bridge_fwd_mont.ml` | Minimal source-level lifetime fix: `fwd_clear_attempt_refs` and a wrapper around `fwd_close_branch_tac_body` that clears `fwd_contra_ref` and `fwd_extra_ineq_ths` on return and on exception. The extracted `FWD_CERT_STANDALONE` block hash is unchanged. |
| `research/receipts/t11_126_4-mathematical-transactions.md` | This receipt (design, sources, implementation, measurements, limitations). |
| `research/receipts/t11_126_4-measurements/` | Compact measurement and test evidence (index below). |

`tools/failed_construction_benchmark.py`, `tests/failed_construction_benchmark_driver.ml`,
`tools/tomont_memory_probe.ml`, `tools/memory_ledger.py`,
`tools/math_state_snapshot.py`, `tools/failure_memory.py`,
`dev/failure_store/*`, `research/decisions/*`, `TODO.md` and all pinned or
historical evidence were left unchanged.

## Design: the mathematical transaction primitive

### 1. Transaction and scope identity; speculative vs committed state

A `Transaction` has a monotonic `tx_id` (`tx-000001`, ...), an optional
`parent_id`, a `ScopeArena` with the same scope identity, an immutable read
snapshot root captured at `begin`, and a private speculative root. Committed
state is a separate immutable `StateSnapshot` owned by `TransactionEngine`.
Reads resolve the speculative root (its own writes first, then its begin
snapshot); no transaction observes another transaction's speculative writes.
`commit_verified` updates committed state atomically; `finish` discards
remaining speculation; `rollback` emits obstruction evidence and ends the
scope.

Invariants:

- **T1 (isolation):** a rolled-back or failed transaction cannot change
  committed state or any other active transaction's visible state.
- **T2 (single writer per scope):** a transaction is `active` or terminal;
  operations on a terminal transaction fail closed.
- **T3 (identity):** committed entries carry the committing `tx_id`, the
  verifier identity, the proof digest, the kernel fingerprint and the parent
  committed digest in a compact `CommitRecord`.

### 2. Immutable/persistent mathematical DAG and structural sharing

`MathNode` is immutable, owns its children strongly, and has a structural
content id (`sha256` of canonical `[op, label, child ids]`).
`WeakInterner` is a `weakref.WeakValueDictionary` keyed by that structural
description: structurally equal nodes created while a node is alive share the
same object; the interner never keeps a node alive by itself. Persistent state
is a deterministic treap (`_PMNode` / `pmap_insert`) with path copying: a write
copies only the search path and shares all untouched subtrees and DAG nodes.
Snapshots are O(1) root captures and remain valid after the originating scope
ends because they hold the immutable root.

### 3. Explicit lifetimes, arenas and dependency-directed reclamation

Each transaction owns a `ScopeArena` that holds strong references to nodes
created in that scope until the scope ends. Closing the arena (`rollback` or
`finish`) clears the arena list, drops the speculative/read roots and marks the
scope closed. No forced garbage collection is called: the DAG is acyclic,
the interner is weak, and reclamation is dependency-directed from live roots
(committed state, snapshots, other active transactions). Nodes shared with a
live root survive; nodes owned solely by a rolled-back scope are unreachable
and reclaimed.

### 4. Compact admissible obstruction/knowledge without proof-state retention

`rollback` first builds an `ObstructionRecord` from bounded metadata only:
schema, content-addressed `obstruction_id`, bounded `obstruction_class`,
bounded statement/detail, only digests of residual and context, transaction
and scope ids, and at most 12 integer statistics. It never accepts or retains
the failed proof state. The record is rejected fail-closed if its canonical
JSON exceeds `MAX_OBSTRUCTION_BYTES = 1024` or has invalid statistics. Long
class/detail/residual inputs are truncated/hashed deterministically.

Admissibility is fixed: `authority = "empirical_strategy_failure"`,
`may_exclude = false`, `exclusion_authority = "scheduling_weight_only"`,
`kind = "mathematical_residual"`, `epistemic_category = "typed-residual"`,
`logical_invalidity = false`. This matches the classification rules of
`dev/failure_store/store.py` (tested against `store.classify({"type": "residual"})`)
and feeds proof-state snapshotting/DSFB scheduling and the defeater ledger as
weighted evidence, never as a refutation. `ObstructionLedger` deduplicates by
`obstruction_id`, counts occurrences, and is bounded by `max_records`
(default 1024), evicting oldest records so ledger bytes can never exceed
`max_records * 1024` bytes.

### 5. Snapshot isolation and verified restore

`StateSnapshot` records `(root, digest, fingerprint, generation, label)`;
`verify` recomputes the digest from the persistent root and checks the kernel
fingerprint. `restore` refuses a non-snapshot, a digest mismatch, or a
fingerprint mismatch (`RestoreRefused`) before changing committed state.
Active transactions keep their begin-snapshot roots and remain isolated across
a restore. This mirrors the trust-fence idea of decision 0017 and
`tools/math_state_snapshot.py` without claiming to serialize HOL theorem values.

### 6. Bounded caches and weak interning

`BoundedCache` is an LRU bounded by both entry count and accounted bytes; an
entry larger than `max_bytes` is refused (`too_large`), and eviction is
bounded. Both the cache bound and weak interning are required: a cache never
retains more than its bounds, and nodes not rooted by committed state,
snapshots, active scopes or the bounded cache are released. The prototype
benchmark and tests clear the cache and observe interner live nodes return to
zero without any forced collection.

### 7. Resource-aware scheduling/admission

`ResourceScheduler` reserves an estimated byte budget per transaction scope,
tracks aggregate `used_bytes` / `peak_bytes`, refuses admission before creating
a transaction when `used + estimate > budget` (`AdmissionRefused`), and
releases the reservation on rollback/finish. `HostMemoryGate` mirrors the
existing `tools/cap.sh` preflight rules (decision 0027 and 0029 context): the
default `legacy_3x` rule requires `MemAvailable >= 3 * cap`; the opt-in
`reserve` rule requires `MemAvailable >= cap + reserve` (default 8 GiB). Unknown
policies, missing/negative available-memory readings and unreadable
`/proc/meminfo` fail closed. The measurement semantics stay separate: GC live
heap and node bytes are not conflated with OS/RSS/cgroup memory, matching
`tools/memory_ledger.py`'s taxonomy principles.

### 8. Verified commit

`commit_verified(name, verifier)` requires a callable verifier that returns a
valid `VerificationWitness` with non-empty checker identity, a 64-hex proof
digest, and the engine's kernel fingerprint. Missing witnesses, `False`/`None`,
verifier exceptions, malformed digests and fingerprint mismatches are all
rejected (`CommitRejected`) with committed state and commit records unchanged.
Only the verified named result is inserted into committed state; nested
transactions cannot bypass the gate into committed state. A rollback after a
verified commit retains that committed result while discarding uncommitted
speculation.

### 9. OCaml path: removing retaining references at source

Inspection found two process-lifetime scratch refs in `tools/bridge_fwd_mont.ml`:
`fwd_contra_ref : thm option ref` and `fwd_extra_ineq_ths : thm list ref`.
They were initialized during an attempt and only reset at the start of the next
attempt, so after a proof closed (success or exception) they retained
proof-context theorems/terms until the next attempt. The fix is minimal and
generic:

- `fwd_clear_attempt_refs ()` sets `fwd_contra_ref := None` and
  `fwd_extra_ineq_ths := []`;
- the original body is `fwd_close_branch_tac_body`; `fwd_close_branch_tac`
  installs fresh scratch state and clears it on both normal return and
  exception.

This removes retaining references at source instead of relying on a forced
major GC. The T11.124.2 `fwd_reclaim_after_failure` helper remains only for
genuinely unreachable transient search allocation (verified in T11.124.2 not to
be a reference-chain holder); it is not used as a lifetime substitute. The
extracted `FWD_CERT_STANDALONE` block hash is identical before and after the
change (`55b18c3a14337417c6a519beda758ff52634631db03e3af09e755b8e99b0688c`), so
the failed-construction benchmark semantics are unchanged.

### 10. Failure modes and fail-closed conditions

- Use of a closed/terminal transaction or arena raises `TransactionInvariantError`
  / `ScopeClosedError`; double rollback or double reservation release fails.
- Oversized or malformed obstruction records raise `ObstructionBoundError` /
  `TransactionInvariantError` before state is discarded.
- Admission over aggregate budget raises `AdmissionRefused` without allocating a
  transaction; unknown or unreadable host-memory state refuses via
  `PolicyRefusal`.
- Unverified, exceptioning, malformed or wrong-fingerprint commit results raise
  `CommitRejected` and never enter committed state.
- Tampered snapshots, digest mismatches or fingerprint mismatches raise
  `RestoreRefused`.
- Unknown obstruction statistic keys/values fail closed; no failed proof state
  is ever accepted into the obstruction record.

## Sources consulted

Network access was available for literature checks (not used by runtime
measurements). The actual URLs fetched on 2026-12-20 were:

- Max Willsey, Chandrakana Nandi, Yisu Remy Wang, Oliver Flatt, Zachary Tatlock,
  Pavel Panchekha, "egg: Fast and Extensible Equality Saturation", POPL 2021,
  arXiv:2004.03082, DOI 10.1145/3434304 — <https://arxiv.org/abs/2004.03082>
  (e-graphs, congruence/rebuilding and hash-consing style sharing).
- "Purely functional data structure", Wikipedia —
  <https://en.wikipedia.org/wiki/Purely_functional_data_structure> (persistent
  data structures; cites Chris Okasaki, *Purely Functional Data Structures*,
  Cambridge University Press, 1998, ISBN 0-521-66350-4).
- "Multiversion concurrency control", Wikipedia —
  <https://en.wikipedia.org/wiki/Multiversion_concurrency_control> (snapshot
  isolation and version reclamation; cites Bernstein & Goodman, ACM Computing
  Surveys 13(2), 1981, DOI 10.1145/356842.356846; Reed 1978).
- "Hash consing", Wikipedia — <https://en.wikipedia.org/wiki/Hash_consing>
  (weak-reference hash tables for structural sharing; cites Filliâtre &
  Conchon, "Type-Safe Modular Hash-Consing", ML 2006).
- "Region-based memory management", Wikipedia —
  <https://en.wikipedia.org/wiki/Region-based_memory_management> (arenas/regions
  and explicit lifetimes; cites Tofte & Talpin, POPL 1994,
  DOI 10.1145/174675.177855; Hanson, 1989).
- "Truth maintenance system" / "Reason maintenance", Wikipedia —
  <https://en.wikipedia.org/wiki/Truth_maintenance_system> (dependency-directed
  backtracking and justification networks; cites Doyle, "A Truth Maintenance
  System", Artificial Intelligence 12(3), 1979).
- "Weak reference", Wikipedia — <https://en.wikipedia.org/wiki/Weak_reference>
  (weak references and discardable caches).

Local sources examined for integration rather than replacing existing
infrastructure:

- `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`
  and `tools/math_state_snapshot.py` (content-addressed nine-layer snapshots,
  trust fence, rollback/branch transitions);
- `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
  and `0029-runtime-stage-cgroup-gate.md`, `tools/memory_ledger.py`,
  `tools/cap.sh` (memory taxonomy, preflight 3× rule and reserve policy);
- `research/receipts/t11_126_6-failed-construction-scaling.md`,
  `tools/failed_construction_benchmark.py`,
  `tests/failed_construction_benchmark_driver.ml` (T11.126.6 benchmark and
  immutable snapshot restoration);
- `research/receipts/t11_124_2_3-holder-rss-comparability.md` and
  `tools/bridge_fwd_mont.ml` (failed-proof holder diagnosis and bounded
  failure path);
- `dev/failure_store/README.md`, `dev/failure_store/store.py`,
  `tools/failure_memory.py`, `research/failure-memory/export.json`
  (empirical strategy failure authority, `may_exclude=false`, typed outcomes);
- `tools/incremental_dsfb.rs`, `tests/defeater_ledger.rs`
  (obstruction-indexed scheduling and append-only defeater status).

## Implementation summary and actual measurements

The prototype is `tools/mathematical_transaction.py` (standard library only),
with the CLI commands `bench` and `ingest-benchmark`. The benchmark runs with
Python's cyclic collector disabled (`gc.disable()`) to demonstrate that
reclamation comes from scope-root removal and weak interning, not a forced
collection; `forced_gc_calls = 0` and `collections_delta = 0` are recorded.

### Host memory and prototype benchmark (capped 1G)

Exact commands:

```bash
free -g | tee research/receipts/t11_126_4-measurements/free_before_prototype.txt
tools/cap.sh --timeout 300 1G -- python3 tools/mathematical_transaction.py bench \
  --out .bench/t11_126_4/bench.json 2>&1 | tee \
  research/receipts/t11_126_4-measurements/bench_stdout.txt
```

Actual `free -g` output before the prototype run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125         113           2           0           9          11
Swap:            125           8         117
```

Actual stdout/stderr (`bench_stdout.txt`):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
failure rollback: N=1:delta_nodes=0,delta_bytes=0,discarded=13,obs_B=733 N=10:delta_nodes=0,delta_bytes=0,discarded=130,obs_B=733 N=100:delta_nodes=0,delta_bytes=0,discarded=1300,obs_B=733 N=1000:delta_nodes=0,delta_bytes=0,discarded=13000,obs_B=733 N=10000:delta_nodes=0,delta_bytes=0,discarded=130000,obs_B=733
obstruction ledger: records=1 bytes=733 occurrences=11111 max_record_bytes=733 byte_slope=0.000 node_slope=0.000
verified commit: n=100 entries=2 reachable_nodes=58 retained_growth=9
verified commit rejection: 5/5 rejected committed_unchanged=True
snapshot isolation: tx1_sees_tx2=False tx2_sees_tx1=False committed_unchanged=True shared_base=49/49
snapshot restore: 100/100 verified final_delta_nodes=0 max_abs_delta=0 slope=0.000
bounded cache: entries=64/64 bytes=5440/65536 evictions=1936 outer_live=0
admission: refusals=1 peak=800000/1000000 live_legacy=refuse live_reserve=refuse
gc: disabled_during_measurement=True collections_delta=0 forced_gc_calls=0
cap.sh: group=3133808 rc=0 sampled_group_peak_rss_kb=28652 max_process_vmhwm_kb=28652 elapsed_s=0.579
```

### Integration with the real T11.126.6 report

Exact command:

```bash
python3 tools/mathematical_transaction.py ingest-benchmark \
  --report research/receipts/t11_126_6-measurements/failed_construction_benchmark.json \
  --out .bench/t11_126_4/ingest.json 2>&1 | tee \
  research/receipts/t11_126_4-measurements/ingest_stdout.txt
```

Actual stdout (`ingest_stdout.txt`):

```text
report: research/receipts/t11_126_6-measurements/failed_construction_benchmark.json sha256=ee4f8995463281a442ac35d09f6696d07a2a967b25e501f551ea4b7b9b7c71bd
gate_passed=True cases=14 committed=9 rejected=0 obstruction_cases=14
failure_events_represented=22321 ledger_records=14 ledger_bytes=12978 obstruction_max_bytes=942/1024
max_abandoned_live_delta_bytes=336 tolerance=2097152 max_legitimate_live_delta_bytes=10800064 max_fail_msg_bytes=77
restore_verified=100/100 committed_entries=10 reachable_nodes=19
```

The ingested report is the committed T11.126.6 measurement (SHA-256
`ee4f8995463281a442ac35d09f6696d07a2a967b25e501f551ea4b7b9b7c71bd`); the tool
imports `tools/failed_construction_benchmark.py` for its schema, allowed
failure prefixes and declared tolerances. Each of the 14 cases with failures
emits one bounded obstruction record (912–942 bytes, below the 1024-byte hard
bound); the 9 cases with verified successful constructions pass the independent
measurement-field checks and are committed through `VerificationWitness`; the
shared schema node is referenced by all 9 committed case nodes (structural
sharing). All measured abandoned live deltas stay within the report tolerance
(max 336 B against 2,097,152 B); the 10,800,064 B legitimate retained growth
is the mixed-retain case and is within its per-retained-theorem tolerance.

### Prototype measured results (from `bench.json`)

| Requirement | Measured result |
|---|---|
| Failure isolation / rollback | For N = 1, 10, 100, 1,000, 10,000 failures, `live_node_delta = 0` and `live_byte_delta = 0`; discarded speculative nodes 13, 130, 1,300, 13,000, 130,000; node and byte slopes `0.000` |
| Compact failure evidence | One deduplicated obstruction record for 11,111 failures; record size constant 733 B; ledger 733 B in total (bound 1,048,576 B for 1,024 records) |
| Bounded caches / weak interning | 2,000 insertions; 64/64 cache entries, 5,440/65,536 cache bytes, 1,936 evictions; oversized entry refused; interner live nodes 64 with cache then 0 after clear |
| Snapshot isolation / structural sharing | Neither transaction sees the other's write; committed digest unchanged; 49/49 base nodes shared with each transaction; tx1 snapshot survives rollback (50 nodes) |
| Snapshot/restore | 100/100 cycles verified; final and max absolute live-node delta 0; slope `0.000`; committed entries return to 1 |
| Verified commit | 100 verified commits; 5/5 unverified/exception/malformed/fingerprint-mismatched attempts rejected with committed state unchanged |
| Resource-aware admission | Aggregate budget 1,000,000 B; 1 refused admission; peak reservation 800,000 B; all 3 reservations released; synthetic and live host-gate refusals recorded |
| No forced GC | `gc.disabled_during_measurement = True`, `collections_delta = 0`, `forced_gc_calls = 0` |

The live host-memory gate correctly returned `refuse` in this session because
`MemAvailable` was `12,591,357,952` B, below both the 3×4G requirement
`12,884,901,888` B and the reserve requirement `12,884,901,888` B (the reserve
default happens to equal 3×4G at 4G cap). That is the fail-closed behavior
being demonstrated, not a benchmark failure.

### OCaml source-level check and selftest

The extraction hash check and the standalone lifetime snippet (which exercises
the same `match ... with | exception exn` cleanup structure) are in
`source_checks.txt`:

```text
$ git show HEAD:tools/bridge_fwd_mont.ml | awk "/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on" | sha256sum
55b18c3a14337417c6a519beda758ff52634631db03e3af09e755b8e99b0688c  -
$ awk "/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on" tools/bridge_fwd_mont.ml | sha256sum
55b18c3a14337417c6a519beda758ff52634631db03e3af09e755b8e99b0688c  -
$ ocaml .bench/t11_126_4/ocaml_lifetime_check.ml
OK: fwd_clear_attempt_refs clears on return and exception
```

Exact selftest command (run after waiting for the 3×4G preflight window; the
first attempt was correctly refused at available memory `11,534,336` kB, then
the preflight passed at `12,983,500` kB):

```bash
tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`selftest_output.txt`; `free -g` before the run is
`free_before_selftest.txt`, available 12 GiB):

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=140 failures=0)
cap.sh: group=3135412 rc=0 sampled_group_peak_rss_kb=273092 max_process_vmhwm_kb=239276 elapsed_s=63.669
```

### Focused Python tests

Exact command:

```bash
python3 -m unittest tests.test_bridge_fwd_cert \
  tests.test_failed_construction_benchmark \
  tests.test_mathematical_transaction \
  tests.test_failure_memory tests.test_memory_ledger \
  tests.test_math_state_snapshot -v
```

Actual result (`unittest_output.txt`; full verbose log saved there):

```text
Ran 95 tests in 3.698s

OK
```

The nine new tests in `tests/test_mathematical_transaction.py` all pass,
including persistent DAG sharing/weak interning without forced GC, failure
isolation and scope lifetime, snapshot isolation/restore/tamper refusal,
bounded admissible obstructions and ledger, bounded cache behavior, resource
admission and host-policy refusal, verified-commit acceptance/rejection, the
prototype benchmark invariants, ingestion of the real T11.126.6 report, and the
OCaml source-level cleanup structure.

## Receipt lint

```bash
python3 tools/receipt_lint.py
```

Actual output (`receipt_lint_output.txt`):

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

## Honest limitations and blockers

- The prototype models mathematical DAG state and transactions in Python; it is
  not wired into the HOL Light kernel theorem representation and does not
  serialize HOL theorem values (decision 0017 explicitly does not marshal them).
  The OCaml-side change is limited to removing two retaining scratch references
  in `tools/bridge_fwd_mont.ml`; the full bridge file cannot be parsed or
  executed standalone without its HOL/bignum environment, so the source change
  is verified by the focused Python structural test, the standalone OCaml
  lifetime snippet, and the unchanged `FWD_CERT_STANDALONE` extraction hash.
  The 140-check selftest exercises that unchanged extracted block, not the
  outer close wrapper.
- `tools/bridge.ml` still has long-lived global caches
  (`bridge_aggregate_cache`, `bridge_aggregate_context`,
  `bridge_cert_carrier_cache`) that can retain terms/theorems across attempts;
  `tools/bridge.ml` is outside this task's permitted write list, so this is
  recorded as a follow-up blocker rather than changed here.
- The prototype benchmark's byte numbers are deterministic per-node accounting
  (node own-size estimate) plus Python weak-interning live counts, not process
  RSS or OS memory return. The real T11.126.6 report integration uses the
  measured HOL Light live-heap deltas (336 B max abandoned delta) and the
  existing gate tolerances; no new HOL Light proof run was performed because
  the extracted certificate block was unchanged.
- The live host-memory policy gate refused the 4G legacy and reserve checks in
  this session because available memory was below the 3× cap requirement; that
  refusal is reported as the fail-closed result. The prototype benchmark used
  `tools/cap.sh` with a 1G cap because it is a small Python process; the OCaml
  selftest used the required 4G cap when the preflight window allowed.
- Network was used only to fetch the literature URLs listed above; no
  measurement, test or runtime path depends on the network.
- The prototype does not generate or write `research/axis-a/*` ledgers,
  `research/defeater-ledger.json`, or `TODO.md`; the orchestrator owns those
  generated/published states.

## Evidence index

| File | Bytes | SHA-256 |
|---|---:|---|
| `bench.json` | 6,511 | `f5fb8647253131ff12aa5164b7dcf3a643aa4a0c94265b47597d64f5b5f34960` |
| `bench_stdout.txt` | 1,214 | `5366c0a583e43c95a317e2e84f02e3f01258bef98969cd430c4ff6e61fef8f68` |
| `free_before_prototype.txt` | 207 | `b417933619337820fa035815a80b5c913eb2a8d6ea33c31f7f0306304bcd97a2` |
| `free_before_selftest.txt` | 207 | `0655ccffd5b09d35bfce01bfcedd026b099704562111f75339db924d04421f02` |
| `ingest.json` | 1,399 | `6f27cfc91c458fa09655dc744eec6adbe6fa746dbf075a12517e777455c9bad4` |
| `ingest_stdout.txt` | 508 | `a205f55d476e3101973bfe68a53a89c53871d1611f7d5733cd2b20eeb00f3431` |
| `ocaml_lifetime_check.txt` | 58 | `58eaa07ec484bd9004e99fcf735278204f21a682dc9af298f2f530c8bb158a6f` |
| `selftest_output.txt` | 319 | `7f06d35b62ef2aa787fb5553b95d6b8e51381f572173c81c7631e92d73a2b345` |
| `source_checks.txt` | 755 | `d09e15382a44924850b503e08cef4a5bd6c7c4cfb3b9ea1d5935203e5fb0debf` |
| `unittest_output.txt` | 15,791 | `250d427d1a24b8d7af889aa6f7c32d6a60bfdeb5addcf9d6d2c3d9820ec4d340` |
| `receipt_lint_output.txt` | 657 | `e5195396efc7f3699c409e27443d4fb311e26130b6a9106d90e7043779833ffc` |
