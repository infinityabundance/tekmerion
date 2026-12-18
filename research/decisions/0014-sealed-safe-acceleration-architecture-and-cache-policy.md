# 0014 — Sealed-safe acceleration architecture and cache policy (T11.116.10)

- **Status:** Accepted (three-mode policy, executable validator/checker, adversarial
  contamination suite and bounded noninterference statement; no kernel, axiom,
  prelude, allowlist, frozen-image-pin or verdict-path change)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-18; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`
- **Related decisions:**
  `research/decisions/0005-preloaded-mont-help-image.md` (development-only
  preloaded image),
  `research/decisions/0009-preloaded-image-trust-fence.md` (default-deny trust
  guard),
  `research/decisions/0011-sealed-clean-image-and-fork-server.md` (allowlisted
  sealed-clean image and fork isolation),
  `research/decisions/0012-bounded-parallel-sealed-batch.md` (bounded workers,
  fresh scratch and no cross-worker state),
  `research/decisions/0013-sealed-clean-cold-runner-and-private-tomont-reclose.md`
  (cold runner; unchanged pins),
  `research/decisions/0010-raised-memory-cap-16gb.md` (16G heavy cap)
- **Related receipt:** `research/receipts/xcii732-sealed-safe-acceleration-policy.md`
- **Related artifacts:**
  `research/sealed/acceleration-policy.json`,
  `tools/acceleration_policy.py`,
  `tests/test_acceleration_policy.py`,
  `research/receipts/xcii732-sealed-safe-acceleration-firing-control.json`,
  `research/sealed/sealed-clean/README.md`

## Context

The sealed-clean image, preloaded-image trust fence and isolated task-local
caches establish separate controls, but acceleration has no single
machine-readable statement of what may cross the sealed boundary or of the
invariant that acceleration changes speed only.  T11.116.10 requires the three
modes, permitted/prohibited cache contents, provenance/capability/namespace
enforcement, an adversarial contamination suite covering the listed attacks,
and an honest boundary statement without claiming a MAC or formal proof.

## Decision

1. **Three explicit modes and one invariant.**
   `research/sealed/acceleration-policy.json` declares `development`,
   `production` and independent `sealed` (`independent_sealed: true` for
   `sealed`; `independent sealed`, `independent-sealed` and `independent_sealed`
   normalize to `sealed`).  The invariant is *acceleration may change execution
   speed only; it never introduces information unavailable under the sealed
   policy*.  The policy names the permitted sealed content classes:
   `approved_immutable_kernel_image`, `foundational_builds`,
   `generic_decoder_tables`, and
   `task_local_interning_factorisation`.  It names the prohibited classes:
   `target_certificates`, `obstructions`, `dev_hints`,
   `cross_task_learned_relationships`, `prohibited_theorem_names`,
   `mont_help_preloaded_image`, and `target_specific_proofs`.  The prohibited
   classes are refused in sealed mode and, for defense in depth, as cache
   content in all modes; development retains only the separately fenced
   development-corpus `Mont_help` trust-guard opt-in (decisions 0005/0009),
   never a sealed-safe cache entry, while production and sealed refuse the
   preloaded image.

2. **Provenance, capability and immutable namespace enforcement.**
   Every cache entry must carry explicit `source`, `basis` and `tags`
   provenance and one of the declared capabilities (`approved-immutable-kernel-image`,
   `foundational-build`, `generic-instruction-effect`,
   `task-local-prefix-simulation`, `content-addressed-lemma`,
   `task-local-interning-factorisation`).  Capability/content class, allowed
   mode, provenance source and basis must match the policy table.  Sealed mode
   requires its mode-specific source (`approved-decoder`,
   `task-local-simulation` or `sealed-task-local-recheck`), exact task-local
   namespace `task-<task_id>` and a matching scope; cross-task/shared namespace
   reuse is refused.  Entries are write-once 0444 with
   `O_CREAT|O_EXCL|O_NOFOLLOW`, verified on load by recomputing entry/payload
   hashes and the key from stored material.  Prohibited provenance terms,
   module/file names, environment tokens and the 118 committed
   `Mont_help`/`Dev_moduli` theorem names are refused fail-closed.

3. **Executable policy checker aligned with existing controls.**
   `tools/acceleration_policy.py` validates the policy against the committed
   `Mont_help` theorem-name table, the sealed-clean allowlist/frozen manifests/
   metadata, the existing isolated cache constants (`instruction_sim_cache.py`,
   `lemma_cache.py`), and the enforcement markers in the fork server, capture
   driver and library trust guard.  It provides `check-entry`, `check-manifest`,
   `check-isolation`, `check-env` and `validate` commands with exit status 3 and
   explicit `reason=` refusals.  It does not replace or weaken any existing
   gate; the image allowlist/manifest/meta pins and frozen trusted-base files
   are unchanged.

4. **Adversarial contamination suite.**
   `tests/test_acceleration_policy.py` contains permanent deterministic tests
   (no HOL run, no fork server) covering every required attack with a refusal
   or isolation reason: prohibited theorem names (`MONT_PIN`, `DEV_B64_EQ`,
   injected provenance tags), poisoned instruction/lemma caches (tampered
   payload/hashes, malformed JSON), modified image manifests (raw-manifest/
   meta pin mismatch and freeze-digest mutation), inherited file descriptors
   (reported inherited/open descriptors above 2 plus required server
   close-fds guard markers), shared temp directories/non-0700/non-fresh/
   unpurged scratch/overlapping paths, prohibited environment variables and
   value tokens, cross-worker communication/setsid/parent-state/duplicate-pid
   and path overlap, cross-task sealed cache entries in both caches,
   `Mont_help`/preloaded-image guard and policy refusals, and sealed cache hits
   without valid provenance (wrong/missing source or capability).  Existing
   live fork/parallel selftests (`tools/sealed_clean_fork_selftest.py`,
   `tools/sealed_clean_parallel_selftest.py`) remain the live enforcement
   evidence for OS process/FD/scratch isolation.

5. **Firing control.**
   `tools/acceleration_policy.py firing-control` re-runs a committed-fixture
   sample (arm/x86 `bignum_add.o`) through cached, cached-replay and uncached
   paths in sealed mode and compares each row with the committed XCII.724
   report rows.  The committed sample report must show identical cached and
   uncached state/verdict rows; it is an isolated effect-level control, not a
   kernel run.

6. **Formal boundary / noninterference statement (bounded, not a proof).**
   - **Assumptions.**  The cache loaders, policy checker, sealed-clean image
     verifier, library trust guard and fork/cold runners execute as trusted code
     on the host.  The host OS supplies the stated process/fork/FD/filesystem
     isolation; no hostile kernel, hypervisor, hardware, or co-resident process
     with the same uid/filesystem access is assumed away.  Hash and namespace
     checks detect corruption and in-boundary tampering but assume no secret
     key, MAC/signature or authenticated remote storage.  Independent sealed
     mode assumes each sealed task uses its own exact task-local namespace and
     only approved generic/foundational content.  No human proof tree is
     accessed.
   - **What the tests demonstrate.**  For the enumerated in-repo attacks the
     checker/loaders/guard refuse fail-closed with named reasons, sealed cache
     entries cannot carry non-sealed provenance or mis-scoped/cross-task data,
     frozen image manifests cannot change without detection, isolation requests
     reject inherited FDs, shared scratch, poisoned environments and
     cross-worker channels, and the cached vs uncached firing-control rows are
     identical to the committed baseline.
   - **Limits.**  This is policy plus executable tests, not a MAC and not a
     mechanised formal noninterference proof.  Static source-marker checks plus
     tests do not verify arbitrary modified binaries or out-of-band channels;
     `tools/sealed_clean_fork_selftest.py` / `parallel_selftest.py` are the
     live controls.  The isolated instruction/lemma caches are not wired into
     the HOL kernel proof path and no kernel wall-time speedup, coverage,
     admission, reserve, synthesis or soundness claim is made.  Aggregate
     process-tree memory is bounded by explicit caps/worker budgets, not
     cgroups.

## Consequences

Any new acceleration cache or content class must be added to the policy JSON
with an explicit mode, provenance/capability and prohibited-content entry, and
the validator plus adversarial tests must continue to pass.  Weakening a
prohibition, changing the sealed-clean allowlist/manifest/meta, or adding a
new trusted-base value requires a new decision and fresh receipt evidence.
