# 0017 — Full mathematical-state snapshots with a trust fence (T11.118.10)

- **Status:** Accepted (standalone security/architecture prototype; no kernel,
  axiom, prelude, sealed-clean allowlist/frozen-pin, trusted-base or
  verdict-path change; no theorem value is marshaled)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-19; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`
- **Related decisions:**
  `research/decisions/0009-preloaded-image-trust-fence.md` (preloaded-image
  guard; unchanged),
  `research/decisions/0011-sealed-clean-image-and-fork-server.md` (allowlisted
  image and fork isolation; pins reused),
  `research/decisions/0012-bounded-parallel-sealed-batch.md` (bounded workers
  and fresh scratch; unchanged),
  `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`
  (mode/prohibited-content policy and bounded noninterference statement; this
  record reuses its prohibited-name table and honest limits),
  `research/decisions/0016-self-containment-admission-condition.md`
  (unchanged)
- **Related receipt:** `research/receipts/xcii757-math-state-snapshots-with-trust-fence.md`
- **Related artifacts:**
  `research/sealed/math-state-snapshot-policy.json`,
  `tools/math_state_snapshot.py`,
  `tests/test_math_state_snapshot.py`,
  `research/receipts/xcii757-math-state-snapshot-results.json`

## Context

T11.118.10 asks for full mathematical-state snapshots extending beyond kernel
initialization to foundational, semantic, structural, relational, algebraic,
residual-directed discovery (DSFB), mathematical-knowledge, construction and
adjudication layers, with immutable content-addressed and semantic-context/
knowledge-policy-bound snapshots, cheap branching/rollback/diff/merge with
assumption/dependency checks, proof-carrying transitions and deterministic
replay.  Security requirements: creation only from kernel replay or an approved
deterministic build (never from a development session by deletion and never
with target-specific or prohibited knowledge), hash-pinning to the sealed-clean
image freeze/build inputs, restore verification of the snapshot hash and
kernel-state fingerprint (constants/axioms/definitions counts plus the
definitions-table digest) before obligations with the fingerprint recorded in
the verdict/manifest, a periodic cold-vs-restored firing control, and the tier
policy that development snapshots are permitted while admitted/reserve verdicts
use cold replay or a same-trusted-run snapshot only and never a persisted
earlier-run snapshot.  The task explicitly asks for a standalone prototype
preferred, with security/replay tests and honest measurements.

## Decision

1. **Nine layered immutable content-addressed state components.**
   A snapshot separates `foundational`, `semantic`, `structural`,
   `relational`, `algebraic`, `dsfb`, `mathematical-knowledge`,
   `construction` and `adjudication` layers.  Each layer is a canonical JSON
   object stored once at `objects/<sha256>.json`; the snapshot manifest
   references layer digests and is stored at `snapshots/<sha256>.json`;
   transition proof sidecars live at `transitions/<sha256>.json`.  Every object
   is write-once (0444), verified by recomputing its SHA-256 and requiring the
   stored bytes to equal canonical JSON, and layer references pin digest,
   schema and byte length.  The snapshot identity is the SHA-256 of the
   canonical manifest.

2. **Creation only from verified kernel replay or an approved deterministic
   build witness.**  `create_snapshot` accepts only `kernel_replay` or
   `approved_deterministic_build`.  The witness must pin the committed
   sealed-clean image's `manifest_sha256` and `image_freeze_digest` (cross-
   checked against `research/sealed/sealed-clean/meta.<arch>.ml`,
   `manifest.<arch>.json` and its recomputed freeze digest), its pinned
   `build_inputs_digest` (the committed manifest's construction, toolchain,
   allowlist and external/dependency-closure digest summary), a
   `state_digest` binding all nine layer digests plus the assumption and
   dependency declarations, and a `kernel_fingerprint` binding the
   foundational layer.  The witness flags `development_session_deletion`,
   `target_specific_knowledge` and `prohibited_knowledge_included` must be
   explicitly false.  Prohibited theorem names from the committed 118-name
   `Mont_help`/`Dev_moduli` table, prohibited module/file names, preloaded-
   image/Marshal tokens and forbidden truthy flags are refused fail-closed.
   The image allowlist is untouched; the prototype never builds a snapshot by
   deleting theorems from a development session and never carries target-
   specific proofs.

3. **Semantic-context and knowledge-policy binding.**  Every snapshot pins its
   semantic context (`id` + digest), knowledge policy (`mode` +
   `policy_digest`), and tier scope (`tier`, `trusted_run_id`, `store_scope`,
   `task_id`, `worker_id`).  Branch, fork, rollback and merge inherit or
   require compatible context/policy/tier; restore verifies the current
   context and policy exactly and refuses mismatches.  The tier policy is
   executable: `development`/`production` persisted snapshots are permitted
   under the full trust fence; `admitted`, `reserve` and `sealed` snapshots
   must be `ephemeral-same-run` (persisted creation is refused), restore
   requires the same `trusted_run_id`, task and worker, and a different run,
   task or worker is refused.  Creation refused for persisted sealed/reserve
   tiers; cold replay is available explicitly through `cold_replay_verdict`
   and `restore(..., cold_replay=True)` with `persisted_snapshot_used: false`.

4. **Restore verifies the trust fence before any obligation.**  Restore checks
   the snapshot raw hash and canonical bytes, layer object hashes and sizes,
   the creation witness digest/pins/flags, the full transition chain by
   deterministic replay, the semantic context, knowledge policy, tier scope,
   task/worker/run isolation, the periodic firing control when attached, and
   the current kernel-state fingerprint.  Only after all checks pass is the
   optional obligation callback invoked.  The verdict and manifest record the
   kernel fingerprint (`constants`, `axioms`, `definitions`,
   `constants_sha256`, `axioms_sha256`, `definitions_table_digest`), the
   definitions-table digest, snapshot/state digests, creation/image/build pin
   digests, isolation summary and `kernel_fingerprint_verified_before_
   obligation: true`.  A fingerprint mismatch (including a contaminated parent
   kernel state), a cross-policy or cross-task restore, or any tampered
   object refuses before the obligation with `obligation_started: false`.

5. **Cheap branch/fork/rollback/diff/merge and proof-carrying transitions.**
   Branch/fork share all unchanged layer objects and write only changed layer
   objects plus a new manifest/transition.  Rollback verifies ancestry and
   reuses ancestor layer references.  Diff reports metadata, assumption/
   dependency and per-layer entry changes.  Merge performs a deterministic
   three-way recursive entry merge plus three-way assumption/dependency and
   layer-requirement merging, refusing entry conflicts, assumption conflicts,
   dependency conflicts, ancestry violations and requirement/declaration
   mismatches.  Every create/branch/rollback/merge sidecar is proof-carrying:
   verification replays the transition from its inputs (including rerunning
   the merge rule) and recomputes the resulting snapshot digest; any forged or
   tampered sidecar is refused.  Deterministic replay produces identical
   manifests and state digests.

6. **Periodic cold-vs-restored firing control.**  `FiringControl` fires every
   policy-defined period (default 3 restores; configurable) and replays the
   snapshot independently from its transition chain, comparing the full state
   record (snapshot/layer/content digests, context, policy, fingerprint,
   assumptions, dependencies).  A mismatch or cold-provider failure sets the
   control `failed_closed` and refuses the restore before any obligation;
   subsequent restores using that control are refused until explicitly reset.

7. **Isolation and parent-state controls.**  Restore checks prohibited
   environment variables and prohibited environment value tokens, checks
   inherited file descriptors when declared or detected (a clean subprocess
   test demonstrates only fds 0/1/2 and rejects an extra inherited pipe),
   requires a fresh private 0700 scratch directory (rejecting non-0700,
   non-empty, symlinked, shared or frozen-image paths), isolates worker/task
   scope, and verifies the immutable store fingerprint is unchanged across the
   restore (parent-state mutation refused).  Restore itself never mutates the
   store.

8. **Honest scope, limits and blockers.**
   This is a standalone Python prototype requested by T11.118.10; it is not
   wired into the production Rust/OCaml construction path (T11.118.16 remains
   queued) and no new standalone prototype rule exception beyond this task is
   claimed.  No theorem value is marshaled and no HOL kernel state is
   serialized: the kernel-state fingerprint is supplied by a trusted replay
   witness and verified for equality, and the test/benchmark fixture fingerprint
   is explicitly synthetic (`synthetic-prototype-fixture-not-a-hol-kernel-run`).
   The measured restore/startup timings and cold-vs-restored multiplier cover
   the standalone prototype on a synthetic nine-layer fixture only; no HOL
   kernel speedup, coverage, reserve, admission, soundness or trusted-base
   claim is made.  The trust fence uses hashes and content addressing, not a
   secret-key MAC or signature, so it detects in-boundary tampering and
   collision-resistance failures but does not authenticate against a hostile
   writer who can rewrite every object and witness (same bounded limit as
   decision 0014); production use requires a trusted kernel-replay witness
   producer and authenticated storage.  No human proof file is accessed and
   the proof exposure log remains 0.  No `src/**` change occurred, so the
   sealed-clean refreeze/identity remains unchanged.

## Consequences

Any new layer, creation source, tier rule, firing-control comparison or
prohibited-content policy change requires updating
`research/sealed/math-state-snapshot-policy.json`, the adversarial tests and a
new decision/receipt.  Wiring this prototype into production must supply a
real trusted kernel-replay witness, keep the no-marshal rule, and preserve the
sealed-clean image pins and preloaded-image trust fence.
