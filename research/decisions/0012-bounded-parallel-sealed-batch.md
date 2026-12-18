# 0012 — Bounded parallel obligations and batch endpoint inside sealed isolation (T11.116.4)

- **Status:** Accepted (sealed-clean fork server batch extension and bounded
  worker pool; no new theorem, axiom, kernel, prelude or allowlist-module
  change; no new trusted-base theorem value)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-18; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0012-bounded-parallel-sealed-batch.md`
- **Related decisions:** `research/decisions/0011-sealed-clean-image-and-fork-server.md`
  (image/allowlist/kernel-replay trust base; this record amends the server
  source, image manifest pins and freeze digests only),
  `research/decisions/0010-raised-memory-cap-16gb.md` (16G heavy cap),
  `research/decisions/0009-preloaded-image-trust-fence.md` (unchanged)
- **Related receipt:** `research/receipts/xcii723-bounded-parallel-sealed-batch.md`
- **Related artifacts:** `tools/sealed_clean_fork_server.ml`,
  `tools/sealed_clean_image.py`, `tools/build_sealed_clean_image.sh`,
  `tools/sealed_clean_capture.py`, `tools/sealed_clean_batch.py`,
  `tools/sealed_clean_parallel_selftest.py`,
  `tests/test_sealed_clean_batch.py`,
  `research/sealed/sealed-clean/manifest.arm.json`,
  `research/sealed/sealed-clean/manifest.x86.json`,
  `research/sealed/sealed-clean/meta.arm.ml`,
  `research/sealed/sealed-clean/meta.x86.ml`

## Context

T11.116.3 provided a single-threaded warm fork server that handles one
obligation at a time with a fresh copy-on-write child, and T11.116.4 asks for
independent obligations/widths/routines to run concurrently under explicit
memory bounds with a batch submission endpoint and deterministic result order,
without weakening sealed isolation or the preloaded-image trust fence.

## Decision

1. **Batch protocol on the same warm server.** A request may carry `batch=1`,
   `batch_id`, `job_count` and `job.<idx>.<id|arch|plugin|plugin_sha256|out|
   isolation|workdir|cleanup>` lines. Single-job requests remain unchanged.
   The server validates every job before forking anything: unknown/duplicate
   keys, missing keys, bad job count/range, wrong SHA, prohibited plugin token,
   wrong arch, workdir freshness/mode/path rules, duplicate job ids and
   overlapping output/isolation/workdir paths are refused fail-closed with no
   child spawned (`REFUSED reason=...`). Batch responses are emitted in
   submission order (`BATCH_BEGIN`, ordered `RESULT` rows, `BATCH_END`),
   never completion order.

2. **Bounded worker pool and explicit memory budgets.**
   `tools/sealed_clean_batch.py` reads available RAM (`free -g`, with
   `/proc/meminfo` fallback), requires the AGENTS §7a 3x heavy-cap safety rule,
   and computes safe concurrency as
   `min(requested, hard_max=64, memory_budget_gb/per_worker_gb,
   available_gb/(3*per_worker_gb))` (defaults: 16G aggregate budget, 4G per
   worker, 16G heavy cap). The server accepts `--max-workers`,
   `--memory-budget-mb` and `--per-worker-memory-mb` and enforces
   `max_workers <= memory_budget_mb / per_worker_memory_mb` (and the hard 64
   limit). Every run remains under `tools/cap.sh`; the parent keeps the outer
   16G cap.

3. **Per-worker hard cap inside each child.** The deterministic generated image
   carries `src/sealed_clean_rlimit.c` (not trusted kernel code), linked into
   the server binary. Each forked child lowers its own soft and hard
   `RLIMIT_AS` to `per_worker_memory_mb` before loading the plugin, so a
   candidate plugin cannot raise the cap back up. The isolation witness records
   `isolation_rlimit_as_bytes`, and the live selftest verifies a 4.5 GiB
   allocation is blocked under the 4 GiB default worker cap.

4. **No cross-worker state or shared scratch.** Each job gets a fresh fork from
   the immutable parent (the parent never loads plugins or accumulates task
   state), closes inherited FDs, runs in its own fresh 0700 scratch directory
   with a unique output/isolation path pair, and is purged after exit. Batch
   validation refuses overlapping paths, and the parent verifies its HOL
   constants/axioms/definitions counts and module sentinel are unchanged. No
   worker receives another worker's task identifier, plugin, definitions,
   sentinel or scratch path.

5. **Re-frozen image and preserved trust fence.** Because the server source is
   part of the frozen image manifest, both architectures were rebuilt and the
   committed manifests/metas re-pinned; the allowlist modules and kernel replay
   semantics are unchanged, and the existing preloaded-image trust guard and
   `Mont_help`/`Dev_moduli` refusals still apply. No new trusted theorem value,
   axiom, kernel source/binary or prelude change is introduced.

6. **Honest scope.** The measured T11.116.4 demo uses sealed-clean decode/warm
   children for serial-vs-parallel deterministic-digest and isolation testing
   and two checked `arm.bignum_add` obligations for the real batch CLI demo.
   It makes no coverage, admission, reserve, synthesis, soundness or
   generalisation claim. Aggregate tree memory is bounded by the per-worker
   `RLIMIT_AS` and explicit worker count, not by cgroups (AGENTS §7a).
