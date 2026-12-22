# Tekmerion architectural doctrine (T11.126.8)

- **Status:** Adopted by `research/decisions/0030-architectural-doctrine-and-898-integration.md`
- **Date:** 2026-12-20
- **Tasks:** T11.126.8 (adopts the doctrine and keeps 898/898 as the objective)
- **Machine-readable tracked progress:**
  `research/doctrine-progress.json` / `research/doctrine-progress.md`
  (generated read-only by `src/bin/doctrine_progress.rs`, checked by
  `target/debug/doctrine_progress --check`)
- **Scope:** Engineering doctrine for memory efficiency and evidence discipline.
  It changes no coverage, reserve, admission, kernel, provenance, trusted-base
  or sealed-policy verdict. It does not weaken the zero-human-proof-consultation
  constraint (`research/axis-a/proof-consultations.jsonl` remains 0 lines).

## 1. The doctrine

> Never compute twice what can be snapshotted.
> Never solve twice what can be canonicalised.
> Never prove individually what can be generalised.
> Never reconstruct what can be incrementally extended.
> Never expand what can be represented compactly.
> Never retain what is mathematically dead.
> Never search blindly where an exact obstruction can guide discovery.
>
> **Fail cheaply, discover efficiently, remember selectively, verify rigorously.**

The doctrine is an ordering discipline, not a licence to trade assurance for
speed. Every optimisation is allowed to change **cost** only. A construction is
still admitted only through the existing kernel/official-evaluator path,
statement and artifact binding, dependency closure, self-containment,
provenance, and independent adjudication.

## 2. Seven invariants: mechanisms, failures, and tracked acceptance gates

Status vocabulary: **implemented** = production-wired and measured;
**prototype** = tested standalone tool, benchmark, or unintegrated subsystem
mechanism; **open** = no concrete mechanism exists. All numeric values below are
derived in `research/doctrine-progress.json` from the cited committed files.

| ID | Invariant | How existing subsystems implement it | How they still fail / honest status | Tracked metric and acceptance gate |
|---|---|---|---|---|
| **I1** | Never compute twice what can be snapshotted. | `src/tools/math_state_snapshot.rs` (nine-layer content-addressed snapshots, trust fence, branch/rollback/merge; decision 0017); `src/tools/mathematical_transaction.rs` (`StateSnapshot` isolation/verified restore); `src/tools/failed_construction_benchmark.rs` immutable theorem-list snapshot restore. | **prototype**: snapshots do not marshal HOL theorem values (decision 0017 forbids it) and are not yet wired into the production construction path. Measured: transaction restore 100/100 with zero node-delta, benchmark restore 100/100 with max abs delta 352 B. | `transactions.restore`, `transactions.snapshot_isolation`, `failed_construction.restore`; check mode requires the reported restore/isolation fields and consistency. |
| **I2** | Never solve twice what can be canonicalised. | Canonical certificates and parsers in `src/tools/linear_bound_cert.rs`, `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`; canonical JSON/manifest content addressing in `src/tools/evidence_store.rs` and `src/tools/math_state_snapshot.rs`; structural node identity in `src/tools/mathematical_transaction.rs`. | **prototype**: canonical certificate/JSON forms exist, but T11.118.11 certified proof-preserving canonicalisation and equivalence recognition remains open; hash/content identity is never assumed to imply semantic equality. | `compact_evidence`, `transactions.snapshot_isolation`; canonical identity must be backed by exact replay/certificate checking. |
| **I3** | Never prove individually what can be generalised. | Bounded generic kernel rules in `tools/bridge_fwd_mont.ml` (carry rows, linear-combination certificate, CG rounding, bounded split, binary-force/carry aggregate; receipts `t11_126_1/.9/.10`); width-parametric lemmas (XCII.729); capability/primitive decomposition in `src/tools/coverage_frontier.rs`. | **prototype**: generic close stops on the 19th outer branch of development `tomont_p384` with `FWD_SPLIT_LIMIT` on 12 residual binary atoms (limit 4); T11.118.13 compositional width-parametric construction remains open; 619 of 898 tasks remain unsupported. | `open_blockers.fwd_mont_branch_19_residual_binary_atoms`, `coverage.unsupported`; blocker must report exact caps and fail-closed refusal. |
| **I4** | Never reconstruct what can be incrementally extended. | `tools/incremental_dsfb.rs` / `src/tools/incremental_dsfb_bench.rs` (incremental exact RREF, right-nullspace restriction, residual propagation, obstruction-directed candidate rejection; XCII.734); persistent DAG/map updates in `src/tools/mathematical_transaction.rs`; incremental re-checking in `src/tools/lemma_cache.rs`. | **prototype**: XCII.734 measured 5.777 ms vs 56.017 ms (9.70x), 3,715 vs 41,132 terms and 124 vs 1,534 row reductions on the longest fixture with identical certificate digests, but the engine is not wired into the production emitter. | `failed_construction.scaling`, `transactions.verified_commit`; report measured incremental gains only as prototype measurements until production-wired and matched. |
| **I5** | Never expand what can be represented compactly. | Compact bounded linear certificates in `tools/bridge_fwd_mont.ml` (T11.123.9); compact obstruction records (bounded at 1,024 B) in `src/tools/mathematical_transaction.rs`; content-addressed compressed/deduplicated evidence in `src/tools/evidence_store.rs`; canonical multiplier/witness certificates in `src/tools/linear_bound_cert.rs`. | **prototype**: compact evidence measured 21.007816x overall (32 receipts, 50,524,301 B → 2,405,024 B), 23.761471x object compression and 1,966,080 B dedup savings; 45.942979x on the 192,182,696 B trace; stores remain out-of-band prototypes, and emitter symbolic expansion (T11.123.6) is open. | `compact_evidence.receipts`, `compact_evidence.huge`, `transactions.failure_rollback.uniform_obstruction`; evidence blobs must stay below 8 MiB and stores must report `within_commit_limit=true` and zero orphans. |
| **I6** | Never retain what is mathematically dead. | Failure rollback/arenas/weak interning in `src/tools/mathematical_transaction.rs`; abandoned-state reclamation benchmark in `src/tools/failed_construction_benchmark.rs`; source-level bounded attempt-scoped caches in `tools/bridge.ml` (T11.126.14); attempt-scoped reference clearing in `tools/bridge_fwd_mont.ml` (T11.126.4). | **prototype** overall, though the bridge cache cleanup is source-wired: T11.126.14 measured aggregate cache entries 200 → 64, context terms 4 → 0, payload 32,552 B → 10,624 B, and exception/normal exit clears to zero. Emitter last-use dead-fact elimination and pebbling (T11.123.4/.11) remain open. | `failed_construction.scaling.slope_bytes_per_failure` (measured 0.000000 B/failure, live delta constant 64 B over N=1..10,000), `transactions.failure_rollback` (node/byte slopes 0.0), `failed_construction.restore`. |
| **I7** | Never search blindly where an exact obstruction can guide discovery. | Obstruction-indexed candidate scoring/rejection in `tools/incremental_dsfb.rs`; exact obstruction/knowledge records with `may_exclude=false` in `src/tools/mathematical_transaction.rs` and `src/tools/failure_store.rs`; failure memory in `src/tools/failure_memory.rs`; public refusal/capability frontier in `src/tools/coverage_frontier.rs`; residual-directed discovery (DSFB) frontier position in `research/16-DSFB-FRONTIER-2026-12.md`. | **prototype**: obstruction-guided prototypes and exact witnesses exist, but autonomous DSFB close and causal advantage are not established (`research/16-DSFB-FRONTIER-2026-12.md`); zero human proof consultations is preserved (log 0 lines). | `open_blockers.fwd_mont_branch_19_residual_binary_atoms`, `strict_admissions.proof_consultation_log_lines`; any non-zero consultation log fails the progress check closed. |

## 3. Nine architectural multipliers: status and evidence

| ID | Multiplier | Status | Concrete repository mechanisms and evidence | Measured evidence in the tracked report | Open requirement / next step |
|---|---|---|---|---|---|
| **M1** | snapshots | **prototype** | `src/tools/math_state_snapshot.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/failed_construction_benchmark.rs`; decision 0017; receipts `t11_126_4`, `t11_126_6`. | Transaction restore 100/100 zero node-delta; benchmark restore 100/100, max abs delta 352 B; snapshot isolation holds with 49/49 shared base nodes. | Production-wire layered snapshots with trust-fence verification before obligations. |
| **M2** | canonicalisation | **prototype** | `src/tools/linear_bound_cert.rs`, `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`, `src/tools/evidence_store.rs`; receipts XCII.756, XCII.733, XCII.734, `t11_126_7`. | Canonical certificate emitter/parser and independent verifier on 6 certified / 5 refused bound fixtures; content-addressed evidence 21.007816x and 45.942979x overall. | Complete T11.118.11 certified proof-preserving canonicalisation/equivalence recognition with correspondence-cost metrics. |
| **M3** | generalisation | **prototype** | `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`, `src/tools/coverage_frontier.rs`; receipts `t11_126_10`, XCII.729; coverage frontier. | Width-generic XCII.729 measured 52.797x total proof speedup and image size 2,239,181 B → 1,742,276 B; generic forward-Montgomery closes 18/19 branches and stops on 12 residual binary atoms. | Capture the 19th-branch state; extend bounded generic closure (T11.126.11) and width-parametric constructors (T11.118.13). |
| **M4** | hash-consing | **prototype** | `src/tools/mathematical_transaction.rs` weak interning + content-addressed nodes; `src/tools/evidence_store.rs` content-addressed chunks; `src/tools/math_state_snapshot.rs` content-addressed objects. | Weak interner: 2,000 insertions, 64 live entries with bounded cache, 0 live after cache clear; evidence dedup saved 1,966,080 B (3.89%) on receipts. | Carry weak interning/content addressing into the shared construction representation; do not treat hash identity as semantic equality. |
| **M5** | liveness | **prototype** (bridge cleanup source-wired; analysis open) | `src/tools/failed_construction_benchmark.rs`, `src/tools/mathematical_transaction.rs`, `tools/bridge.ml`, `tools/bridge_fwd_mont.ml`, `src/tools/memory_ledger.rs`; receipts `t11_126_6`, `t11_126_14`, `t11_126_4`. | Abandoned-state live-delta slope 0.000000 B/failure; mixed drop 10,000 steps ends at 96 B; legitimate retained growth 10,800,064 B for 5,000 theorems (2,160.0128 B/theorem); bridge caches bounded at 64 entries and attempt-exit clears. | Implement emitter last-use dead-fact dropping and pebbling-aware scheduling (T11.123.4/.11); keep the source-wired bridge cleanup measured. |
| **M6** | incremental computation | **prototype** | `tools/incremental_dsfb.rs`, `src/tools/incremental_dsfb_bench.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/lemma_cache.rs`; receipt XCII.734. | Longest fixture incremental 5.777 ms vs 56.017 ms full recompute (9.70x), 3,715 vs 41,132 terms, 124 vs 1,534 row reductions, identical certificate digests. | Integrate the incremental exact engine into production construction and measure matched end-to-end runs. |
| **M7** | DSFB | **prototype** | `tools/incremental_dsfb.rs`, `src/tools/linear_bound_cert.rs`, `src/tools/failure_memory.rs`, `src/tools/coverage_frontier.rs`; `research/16-DSFB-FRONTIER-2026-12.md`. | Obstruction candidate rejection measured in XCII.734; obstruction ledger holds 11,111 occurrences in one 733 B record; proof-consultations log is 0 lines. | Advance obstruction-indexed discovery to a kernel-checked development close with a measured causal ablation; do not claim autonomy. |
| **M8** | dependency-directed invalidation | **prototype** | `src/tools/mathematical_transaction.rs`, `tools/incremental_dsfb.rs`, `src/tools/lemma_cache.rs`, `src/tools/failure_store.rs`; receipts `t11_126_4`, XCII.734. | Rollback live node/byte slopes 0.0; snapshot rollback survival and transaction isolation measured; dependency-directed partial recomputation in the incremental engine. | Wire dependency-directed invalidation into the shared construction context and streaming certificate/proof replay (T11.118.16, T11.124.9). |
| **M9** | memory-aware planning | **prototype** (taxonomy/gates implemented; planner open) | `src/tools/memory_ledger.rs`, `tools/cap.sh`, `tools/cap_rss.sh`, `src/tools/mem_policy.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/tomont_memory_diagnosis.rs`; decisions 0027/0029; receipts `t11_126_5`, `t11_126_13`, `t11_126_4`. | Pinned baseline verified at 404,275,200 B; matched-policy overall gate fails at ratio 1.243496; supplemental runtime-stage gate passes at 1.017844; host admission refuses fail-closed; cache/obstruction bounds measured. | Turn taxonomy and gates into the predictive planner `J(d) = alpha*T + beta*M_peak + gamma*A + delta*S` subject to identical assurance. |

## 4. Integration with DSFB, transactions, snapshots, canonicalisation, provenance and adjudication

The multipliers are one pipeline, not nine unrelated optimisations:

1. **Speculate inside a transaction.** A construction begins from an immutable
   snapshot, creates a speculative DAG, and either commits through a
   verification witness or rolls back to an explicit scope arena
   (`src/tools/mathematical_transaction.rs`; `src/tools/failed_construction_benchmark.rs`).
2. **Extend and represent incrementally/compactly.** Reuse certified canonical
   state, incrementally update exact RREF/nullspace/residual state
   (`tools/incremental_dsfb.rs`), and keep certificates/obstruction records
   compact (`src/tools/linear_bound_cert.rs`, `src/tools/mathematical_transaction.rs`).
3. **Remember only admissible knowledge.** A failed construction leaves at most
   a bounded obstruction record (<= 1,024 B, `may_exclude=false`) for
   residual-directed discovery scheduling; it never retains the failed proof
   state and never becomes a refutation.
4. **Discard dead state.** Rollback clears speculative roots/arenas; bridge
   caches are bounded and attempt-scoped (`tools/bridge.ml`,
   `tools/bridge_fwd_mont.ml`); no forced GC is used as a substitute for
   ownership.
5. **Verify before remembering.** Commit requires a verification witness,
   kernel fingerprint, proof digest and parent state digest; restore verifies
   snapshot bytes, layer hashes, trust fence and kernel fingerprint before any
   obligation runs (decision 0017).
6. **Preserve provenance and adjudication separately.** Efficiency artefacts
   remain metadata/storage/planning devices. They cannot write the coverage
   ledger, change reserve membership, bypass official-evaluator/kernel
   verdicts, or import target knowledge into sealed mode. Provenance classes,
   self-containment and the clean-provenance third headline stay exactly as the
   committed tools define them.

## 5. Concrete tracking gates and metrics

The accepted tracking artefact is produced by:

```sh
target/debug/doctrine_progress
target/debug/doctrine_progress --check
```

`--check` fails closed when the tracked JSON/Markdown is missing, stale (any
declared source digest changed), missing required fields, missing an invariant
or multiplier, uses an unknown status, references a missing mechanism/evidence
path, has an inconsistent memory ladder or blocker, has a tampered pinned
baseline, or finds the proof-consultations log non-empty.

Required tracked gates:

- **Coverage/assurance:** official accepted 279/898 (31.07%), unsupported 619,
  recorded failures/superseded 0/0; strict self-containment 246 accepted + 33
  pending repair (12 distinct unbound identifiers, 37 occurrences); post-lock
  clean-provenance self-contained 1; proof-consultations log 0 lines.
- **Memory ladder:** pinned pre-programme completed baseline 404,275,200 B
  (content sha256 verified); ladder rungs 5x/10x/25x/50x/100x anchored to
  completed checked runs. Best completed checked witness whole-capture value is
  333,594,624 B (raw ratio 1.211876x; T11.126.14 run 348,102,656 B, raw
  1.161368x); **no rung is met** and no gate-verified pinned reduction exists
  because the permanent-pin comparison is `not_comparable` on compile policy.
  The matched-policy overall gate honestly fails at ratio 1.243496; the
  supplemental runtime-stage gate passes at 1.017844 (267,190,272 → 271,958,016
  B) and is not a whole-capture pass.
- **Failed-construction/transaction gate:** benchmark gate passed, zero errors,
  kernel fingerprint unchanged; live-delta slope 0.000000 B/failure; restore
  100/100 with max abs delta 352 B; transaction rollback slopes 0.0, cache
  bounded 64/64 and 0 live after clear, real-report ingest 14 cases / 9
  committed / 0 rejected / 22,321 failure events with 336 B max abandoned delta.
- **Compact evidence:** receipts 21.007816x overall, huge trace 45.942979x
  overall, both `within_commit_limit=true`, zero orphans, max store file below
  the 8,388,608 B limit.
- **Blockers:** forward-Montgomery 19th branch has 12 residual binary atoms
  (split limit 4), peak cgroup 1,233,027,072 B, checked=false, run_rc=5; the
  sub-gigabyte completed-proof target (threshold 1 GiB = 1,073,741,824 B) is not
  met; 619 unsupported coverage rows and 33 pending strict-repair rows remain.
- **Blob discipline:** committed report JSON is 45,525 B and Markdown 22,157 B
  (both far below 8 MiB); every committed evidence blob stays below the 8 MiB
  hard limit.

## 6. Translation to strict admissions toward 898/898

**898/898 is the objective; 279/898 is the current measured state.** Efficiency
work does not add an accepted row by itself. The translation is:

1. **Capability → constructor → row:** generic bounded certificates/generalised
   rules (I3, M3) reduce per-obligation proof cost and can close more tasks, but
   a row moves only after official-evaluator/kernel acceptance and independent
   admission.
2. **Memory/transaction discipline → fewer failed attempts:** snapshots,
   incremental extension, bounded caches and rollback (I1, I4, I6, M1, M5, M6,
   M8) make failed constructions cheap and bounded, enabling more experiments
   per unit of time/memory under the same gate. They never yield verdict credit.
3. **Obstruction-guided discovery → better ordering:** exact obstruction
   records and candidate rejection (I7, M7) prioritise which obligations to
   attempt, without changing what counts as proof or importing prohibited
   knowledge.
4. **Strict assurance grows separately:** repair of the 33 pending-repair rows
   is a strict-admission action within the existing 279 accepted rows; growing
   the clean-provenance third headline (currently 1) is a provenance action;
   neither is substituted for official coverage and neither edits the
   historical ledger.
5. **Next admissions actions:** N1 close the 19th branch with a generic bounded
   certificate; N2 promote prototypes into the production construction path
   with matched measurements; N3 sanctioned strict-repair path; N4 clean
   provenance constructions; N5 meet the sub-gigabyte checked target before
   sealed/reserve planning.

Non-negotiable constraints remain: official-evaluator/kernel acceptance;
statement/artifact/dependency/provenance binding; zero human proof consultation;
sealed noninterference and trusted-base decisions unchanged; no coverage or
generated axis-a ledger edits from optimisation work; no claim of mathematical
or independence advantage without the corresponding receipt.

## 7. Literature and prior art (honest sources)

Fetched on 2026-12-20 for this doctrine (not used by any runtime path):

- M. Willsey, C. Nandi, Y. R. Wang, O. Flatt, Z. Tatlock, P. Panchekha,
  **egg: Fast and Extensible Equality Saturation**, POPL 2021,
  arXiv:2004.03082, DOI 10.1145/3434304 — <https://arxiv.org/abs/2004.03082>
  (e-graphs, congruence/rebuilding, sharing).
- **Purely functional data structure**, Wikipedia (retrieved 2026-12-20) —
  <https://en.wikipedia.org/wiki/Purely_functional_data_structure> (persistent
  structures; cites Okasaki, *Purely Functional Data Structures*, CUP 1998).
- **Hash consing**, Wikipedia (retrieved 2026-12-20) —
  <https://en.wikipedia.org/wiki/Hash_consing> (structural sharing via weak
  hash tables; cites Filliâtre & Conchon 2006).
- **Reason maintenance / truth maintenance system**, Wikipedia (retrieved
  2026-12-20) — <https://en.wikipedia.org/wiki/Truth_maintenance_system>
  (justifications and dependency-directed backtracking; cites Doyle 1979).
- **Incremental computing**, Wikipedia (retrieved 2026-12-20) —
  <https://en.wikipedia.org/wiki/Incremental_computing> (dependency-graph
  incremental recomputation; cites Acar 2005, Hammer et al. 2009).

Previously recorded sources in the programme receipts:

- `research/receipts/t11_126_4-mathematical-transactions.md` records URL
  checks on [multiversion concurrency control](https://en.wikipedia.org/wiki/Multiversion_concurrency_control),
  [region-based memory management](https://en.wikipedia.org/wiki/Region-based_memory_management),
  [weak references](https://en.wikipedia.org/wiki/Weak_reference) and
  [truth maintenance](https://en.wikipedia.org/wiki/Truth_maintenance_system).
- `research/receipts/t11_126_7-compact-evidence-infrastructure.md` records
  [Git objects](https://git-scm.com/book/en/v2/Git-Internals-Git-Objects),
  [FastCDC (USENIX ATC 2016)](https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia)
  and [SQLite `CREATE INDEX`](https://www.sqlite.org/lang_createindex.html).

These sources are design context only. The repository's measured claims are
those in `research/doctrine-progress.json` and the cited committed receipts; no
external performance or coverage claim is imported.

## 8. Timeless laws and foundational capabilities (T11.128.2, decision 0039)

Adopted additively by
`research/decisions/0039-timeless-architectural-laws-and-foundational-capabilities.md`
(referencing decisions 0030, 0031 and 0038; existing history preserved).
Machine-readable checklist: `research/doctrine-laws-checklist.json`; checker:
`target/debug/t11_128 doctrine-laws --check` (`src/tools/doctrine_laws.rs`).

### 8.1 Six timeless architectural laws

1. **L1 — Mathematics must outlive implementation.**
2. **L2 — Trust must be reconstructable.**
3. **L3 — Knowledge must be cumulative.**
4. **L4 — Nothing unverified may silently acquire verified status.**
5. **L5 — Complexity must justify its existence.**
6. **L6 — Assurance machinery must itself be subject to assurance.**

### 8.2 Seven foundational capabilities

| id | capability |
|---|---|
| `soundness` | **soundness** |
| `semantic_correspondence` | **semantic correspondence** |
| `canonical_mathematical_knowledge` | **canonical mathematical knowledge** |
| `formal_evidence_lifecycle` | **formal evidence lifecycle** |
| `recoverable_foundations` | **recoverable foundations** |
| `resource_efficient_reasoning` | **resource-efficient reasoning** |
| `explicit_epistemic_boundaries` | **explicit epistemic boundaries** |

### 8.3 Queue-addition rule

Every future TODO addition must advance one objective from the seven
capabilities without expanding the TCB. Existing TODO items at adoption time are
grandfathered by identifier in `research/doctrine-laws-todo-baseline.json`; any
new item must carry an inline `Doctrine: objective=<capability>; tbc_impact=...`
declaration or a matching checklist entry. Missing, undeclared, multi-objective
or TBC-expanding declarations are refused fail-closed by the native checker.
This section is an engineering rule and executable checklist, not a mechanised
kernel proof and not a change to any coverage, reserve, admission, kernel,
provenance or sealed-policy verdict.
