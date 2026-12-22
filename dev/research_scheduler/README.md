# Research scheduler (development tool)

`research_scheduler` (native `src/bin/research_scheduler.rs`, port of the retired
`dev/research_scheduler/schedule.py`, recorded in
`research/rust-port-deletions.json`) implements T11.81.9 / T11.86.3.3–.5: a
deterministic, provenance-carrying scheduler over every `status=unsupported`
task in `research/axis-a/coverage.csv`.

It is **advisory only**. It does not change coverage, does not admit a proof,
does not touch `src/**`, `Cargo.toml`, `TODO.md`, `README.md`, `CLAIMS.md`, or
any evidence/frozen file, and it infers **zero** impossibilities.

Native Rust binary only. No network, HOL or Python runtime.

## Run

From the repository root:

```sh
target/debug/research_scheduler
```

Default outputs (both generated; neither is hand-edited):

- `research/assessments/xcii472-schedule.json` — full machine-readable schedule
- `research/assessments/xcii472-research-scheduler.md` — generated assessment

The command prints the top 15, the measured totals, the selection summary, the
failure-store summary, the output paths, and the SHA-256 of the JSON. The same
command is recorded inside `xcii472-schedule.json` and the generated Markdown.

Useful options:

```sh
target/debug/research_scheduler --shortlist 30 --quota 0.25
target/debug/research_scheduler --capabilities dev/research_scheduler/capabilities.json
target/debug/research_scheduler --help
```

## Measured inputs

| Input | Use |
|---|---|
| `research/axis-a/coverage.csv` | Every row. The `status=unsupported` rows are the scheduling universe; the exact total is printed and stored in the generated schedule. |
| `research/axis-a/coverage-summary.json` | Cross-check: total, unsupported, per-arch unsupported counts. A mismatch is a refusal. |
| `research/axis-a/coverage-by-op.csv` | Cross-check: per-op unsupported counts. A mismatch is a refusal. |
| `research/axis-a/coverage-by-family.csv` | Cross-check: per-family unsupported counts. A mismatch is a refusal. |
| `dev/research_scheduler/capabilities.json` | Declared operation-to-capability map. Every unsupported op is either mapped once or listed as `unmapped` with a reason; a duplicate or missing assignment is a refusal. |
| `research/failures/index.json` + records | Failure events, links, diagnoses and negative knowledge. Every record file is re-hashed; its file name must equal the SHA-256 of its bytes. |

The `xcii464` 50-variant manifest is **not** read. It is a generality
experiment, not coverage.

## Clustering

`R` and `G` are measured, never invented:

- Clusters are `op` values. The `(op, family)` view is emitted separately as
  `family_subclusters`; both views sum to the same unsupported total (asserted by the tests).
- `R` = number of unsupported tasks in the op cluster.
- `G` = `distinct families × distinct architectures`. An empty family is
  counted as the literal `(unassigned)` family, so it is visible rather than
  silently dropped. `G` is a spread, not a probability.

Every cluster row shows exact task counts, the per-family and per-architecture
breakdown, the distinct family/architecture lists, and every failure-store
entry that mentions the cluster (matched through the task id before the first
`/` in an event's `attempt`).

## Capability-level ranking (T11.87.4)

The scheduler also emits a ranking above the operation level. The grouping is
**declared**, not inferred: `dev/research_scheduler/capabilities.json` maps each
unsupported `op` to one mathematical capability and records a `source` and
`rationale` for every capability. An operation whose name does not identify one
mathematical capability is listed under `unmapped` with a reason and is not
scored. The current map has 12 capabilities, 51 mapped operations and one
unmapped operation (`copy`), accounting for 641 mapped tasks plus 1 unmapped
task = the same **642** unsupported tasks.

For a capability cluster:

- `R` = blocked tasks across every mapped op.
- `G` = `distinct_ops × distinct_families × distinct_architectures`, all
  measured from `coverage.csv`; the distinct op/family/architecture counts are
  also reported separately.
- `P`, `C`, `V` and `eps` are the **same uncalibrated priors** used by the
  operation ranking, and the formula is the same.
- The rare-cluster quota (`mark_rare` + `select_shortlist`) is reused
  unchanged. Rareness is still a measured task-count property, not a
  probability.

The operation-level ranking remains available under `clusters`; the capability
ranking is under `capability_clusters`, with its own `capability_map`,
`capability_counts`, `capability_rarity` and `capability_selection`. The
command prints the capability top 10 first, then the operation top 15. The
generated JSON and Markdown are emitted by the script; neither is hand-edited.

Empirical failures are aggregated into a capability by union of its ops'
records. Negative knowledge with `may_exclude_in_its_domain=false` never
removes a capability; every capability reports
`scheduler_inferred_impossibilities = 0`.

## Ranking formula

```text
S = P * G * R * V / (C + eps)
```

| Symbol | Meaning | Provenance |
|---|---|---|
| `R` | unsupported tasks in the cluster | measured from `coverage.csv` |
| `G` | distinct families × distinct architectures | measured from `coverage.csv` |
| `P` | tractability placeholder, default `0.5` | **uncalibrated prior** |
| `C` | relative cost placeholder, default `1.0` | **uncalibrated prior** |
| `V` | research value, default `1.0` | **uncalibrated prior** |
| `eps` | denominator guard, default `1e-9` | **uncalibrated prior** |

`P`, `C`, `V` and `eps` live in `dev/research_scheduler/priors.json`, with an
explicit `source` and `rationale` for each. The file is labelled
`uncalibrated_prior`; every row reproduces that label in its `provenance` map.
Optional per-op overrides under `overrides` must also be labelled
uncalibrated. Ties break by larger `R`, then larger `G`, then cluster name.
There is no timestamp or randomness in the ranking.

## Exploration quota

The shortlist takes the top `budget - q` clusters by score, where
`q = floor(quota_fraction × budget)` (at least 1 when the quota is non-zero).
It then fills `q` slots from **rare** clusters outside that base, in score
order, and fills any remaining slot with the next-ranked cluster.

Rare means the measured task count is at or below the lowest
`rarity_fraction` of clusters by count, ties included. The defaults in
`priors.json` are `quota_fraction = 0.2` and `rarity_fraction = 0.25`; both
are parameters and `--quota` overrides the quota fraction. The JSON reports
`quota_slots`, `reserved_rare_slots`, `rare_in_shortlist` and
`quota_satisfied`, and each shortlist row says `score_rank`,
`exploration_quota` or `rank_fill`.

## Failure awareness

- A cluster with an established `resolved_by` edge among its recorded events
  is reported as `established_resolution_available`, and the edges are shown.
- A cluster with only empirical negative knowledge is reported as
  `empirical_negative_knowledge_only`. If
  `may_exclude_in_its_domain` is `false`, the report says explicitly that this
  is **not an impossibility**.
- A cluster is never removed because of an empirical failure.
- `certified_impossibilities` is copied from the failure store and checked
  against the records; `scheduler_inferred_impossibilities` is always `0`.
- An event about an accepted sibling task is still reported under its op, with
  the event's task status shown. It is not hidden.

## Refusals

Missing or inconsistent inputs exit with status `2` and one line:

```text
schedule: refused: <reason>
```

No traceback is printed and no output file is written. Refusals cover a
missing CSV/JSON/index/prior file, a malformed prior file, a coverage summary
or counts CSV that disagrees with `coverage.csv`, and a failure record whose
hash does not match its file name.

## Tests

```sh
cargo test --offline --test t11_131_8e_python_test_batch research_scheduler
```

The tests cover the measured counts and summary agreement, determinism across
two runs, the rare-cluster quota (and its `0` parameter), empirical failures not
excluding a cluster, the clean missing-CSV refusal, and the uncalibrated label
on every prior. The capability tests additionally cover mapping-total
reconciliation to 642 (and the op set to 52), the explicit unmapped operation,
capability-ranking determinism, the reused quota firing on capabilities, and
empirical failures not excluding a capability.

## Provenance and limits

The generated Markdown records input SHA-256 digests and the SHA-256 of
`xcii472-schedule.json`. Re-running the command reproduces both files
byte-for-byte. The scheduler deliberately does not estimate `P`, `C` or `V`
from outcomes; those values are placeholders until a separate calibration
item supplies measured values. `G` is a family/architecture spread (and, at
capability level, an op × family × architecture spread), not a generalisation
factor, and it must not be read as a probability. The capability grouping is a
reviewable declaration in `capabilities.json`, with its own source and rationale
per capability; changing that grouping is a research decision, not a scheduler
inference.
