# Sealed-clean kernel image and warm fork server (T11.116.3 / T11.116.4 / T11.116.5)

This directory holds the explicit allowlist and frozen manifests for the
sealed-clean HOL/kernel image, plus the decision records
`research/decisions/0011-sealed-clean-image-and-fork-server.md`,
`research/decisions/0012-bounded-parallel-sealed-batch.md` and
`research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`.

## What the image is

The image is assembled **only** from `allowlist.json`:

- stamped HOL kernel/environment: `Hol_lib`, `Hol_loader`, `Bignum`
  (`.bench/hol-light-stamp3/hol_lib.cmxa`, `hol_lib.a`, sources/objects);
- approved machine semantics and generic tactics: `X25_prelude_arm` or
  `X25_prelude_x86`, `X25_defs`;
- Approved generic definitions only: `X25_bignum_defs`.

The generated image also carries the deterministic legacy C stub
`src/sealed_clean_rlimit.c` for the frozen image file set; since T11.136.9 the
fork-server child does not use `RLIMIT_AS`.  The child is confined by a
per-child cgroup v2 `memory.max`/`memory.swap.max=0` (see below).  The stub is
not part of the trusted kernel.

It is never built by deleting theorems from a development session, never
contains target-specific proofs/relationships/search hints, and never contains
or loads the development `Mont_help` image (`Mont_help`/`Dev_moduli` modules
are refused).  No theorem value is marshaled: the real kernel evaluates the
approved prelude/definitions in the parent at initialization, preserving
kernel-replay semantics.

`manifest.<arch>.json` records the full dependency closure (file digests and
`ocamlobjinfo` module imports/CRCs), all image file digests, the toolchain and
the canonical `freeze_digest` fixed before any evaluation.  The generated
`meta.<arch>.ml` pins the manifest SHA-256, freeze digest and every allowed
image file digest for the fork server.

## Build and audit

```sh
# build the frozen image + deterministic server binary (one heavy process at a time)
tools/build_sealed_clean_image.sh --arch arm --out .bench/sealed-clean --cap 16G --timeout 300
tools/build_sealed_clean_image.sh --arch x86 --out .bench/sealed-clean --cap 16G --timeout 300

# verify the frozen image, closure, policy and existing preloaded trust fence
target/debug/sealed_clean_image audit \
  --image .bench/sealed-clean/arm/image \
  --meta .bench/sealed-clean/arm/build/sealed_clean_meta.ml

# deterministic check: rebuild into two fresh dirs and compare manifest/meta/image bytes
```

The committed `manifest.arm.json`/`manifest.x86.json` and
`meta.arm.ml`/`meta.x86.ml` are the frozen pins; a rebuild must reproduce them
byte-for-byte (the server binary is built from them and is git-ignored under
`.bench`).

## Sealed-clean capture through the warm fork server

```sh
tools/cap.sh --timeout 300 16G -- target/debug/sealed_clean_capture \
  --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm \
  --statement research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt \
  --object .bench/s2n-bignum/arm/generic/bignum_add.o \
  --answer research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer \
  --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t1111163/capture_add --cap 16G --timeout 300
```

For a long-lived warm server, start
`.bench/sealed-clean/arm/bin/sealed_clean_server.exe --image ... --socket ...`
once and pass `--server-socket <sock> [--server-log <log>]` to
`native sealed_clean_capture`.  Each obligation gets a fresh fork child
(closed inherited FDs, fresh 0700 scratch dir, plugin loaded in child only,
parent HOL state verified unchanged, scratch purged).

The driver refuses `--extra-module mont_help` / `dev_moduli` (only
`x25_bignum_defs` is allowed), checks every library file digest against the
frozen image, runs the existing `native library_trust_guard` (so a preloaded
Mont_help marker/Marshal library is refused without any dev opt-in), refuses
reachable upstream proof modules, and runs the same independent adjudicator as
`tools/sealed_capture.sh`.

## Cold single-obligation mode (T11.117.2)

For a reserve or witness obligation that must run cold without the fork server,
pass `--mode cold` to `native sealed_clean_capture`.  The driver builds the
same per-obligation `.cmxs` plugin and, outside the frozen image directory,
compiles the cold loader from `tools/sealed_clean_cold_main.ml` and the
committed `meta.<arch>.ml` pin.  The cold loader verifies the manifest SHA-256,
file set/digests and prohibited-token policy, records the pre-plugin
kernel-state fingerprint (constants/axioms/definitions counts and digests),
verifies the plugin SHA/tokens, loads the plugin with `Dynlink` and exits.  It
has no fork, socket or batch state; the image freeze digest is unchanged.  The
allowlist and Mont_help/Dev_moduli/preloaded-image refusals are identical to
the fork mode.

## Bounded parallel batch endpoint (T11.116.4)

The same warm server accepts a deterministic batch request (`batch=1`,
`batch_id=...`, `job_count=...`, `job.<idx>.<field>=...`) on one Unix socket.
Every job is validated before any child is forked (wrong SHA, prohibited token,
wrong arch, duplicate id, overlapping paths, bad job counts and per-job memory
over budget are refused with no spawn). The parent schedules at most
`--max-workers` fresh copy-on-write children concurrently, where the effective
worker count is `min(requested, memory_budget_mb / per_worker_memory_mb)` (hard
limit 64), and additionally admits a job only while the sum of the active
jobs' memory caps is within `memory_budget_mb`.

At startup the server detects a writable delegated cgroup v2 parent (the
nearest ancestor of its own cgroup that exposes `memory` in
`cgroup.controllers` and `cgroup.subtree_control`), creates a server root
cgroup with `memory.max = memory_budget_mb` and `memory.swap.max = 0`, and
enables `+memory` for its children.  It fails closed
(`cgroup-v2-unavailable:<blocker>` or `cgroup-v2-server-root:<reason>`) when
no such parent exists; it never silently falls back to `RLIMIT_AS` as the sole
limit.  Before forking a job the server creates a child cgroup, writes the
job's `memory.max` and `memory.swap.max = 0` and verifies both read back; a
refused request is answered `REFUSED reason=cgroup-child-setup:<reason>` with
no child spawned.  A job may pass `memory_mb=<MiB>` in its descriptor to
request a higher per-job limit up to the aggregate budget (default:
`--per-worker-memory-mb`).  Each child moves itself into its cgroup and
verifies its `/proc/self/cgroup` path and both limits before
`Dynlink.loadfile`, then writes `isolation_memory_limit_kind=cgroup-v2`,
`isolation_memory_max_bytes`, `isolation_memory_swap_max_bytes=0` and
`isolation_cgroup` to its isolation sidecar.  Children stay in the parent
process group (no `setsid`), have distinct 0700 scratch directories, closed
inherited FDs, and are purged after exit; the child cgroup is removed after
the child is reaped.  Responses are emitted in submission order
(`BATCH_BEGIN`, ordered `RESULT` rows, `BATCH_END`), independent of
completion order; progress lines go to the server log.

Example bounded obligation batch (run under `tools/cap.sh --timeout ... 16G --`):

```sh
target/debug/sealed_clean_batch \
  --spec batch.json --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t1111164/obligation_batch \
  --workers 2 --memory-budget-gb 16 --per-worker-memory-gb 4 --cap 16G --timeout 300
```

`native sealed_clean_batch` computes safe concurrency from `free -g` and the
3x-cap safety rule, builds obligation plugins via `sealed_clean_capture` (native)
--build-only` under the compile cap, sends one batch, adjudicates each job and
writes `batch-manifest.deterministic.json` (ordered, timing-free records with a
canonical `deterministic_results_digest`) plus `batch-manifest.json` (same order
with timings/PIDs).

## Live isolation/adversarial selftest

```sh
# single-request isolation regression (25 checks)
tools/cap.sh --timeout 600 16G -- target/debug/sealed_clean_fork_selftest \
  --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t1111163/selftest --cap 16G --timeout 300

# bounded parallel batch + isolation/adversarial selftest (23 checks)
tools/cap.sh --timeout 900 16G -- target/debug/sealed_clean_parallel_selftest \
  --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t1111164/parallel_selftest --cap 16G --timeout 300
```

They check warm child startup, distinct PIDs, open FDs = 0,1,2, parent process
group preservation (no `setsid`), COW cross-child isolation (child definition
and sentinel mutation not visible in parent or later child), scratch purge,
plugin SHA/token refusals, workdir freshness/mode refusals, frozen-image path
refusal, poisoned environment and tampered-manifest startup refusals, and that
the existing preloaded `Mont_help` trust fence still refuses its library. The
parallel selftest additionally verifies serial-vs-parallel deterministic
digest/order equality, repeat-batch digest equality, max_active/interval
overlap bounded by `max_workers`, per-worker cgroup v2 `memory.max` /
`memory.swap.max=0` witness, a >limit allocation probe stopped by the cgroup
limit, a heavy job requesting a higher per-job `memory_mb` cap, adversarial
batch refusals before spawn, and the batch CLI manifest.

## Instruction-effect and prefix simulation cache (T11.116.5)

`native instruction_sim_cache` is an **isolated** task-local cache layer for
decoded instruction effects (`(instruction bytes, arch)`) and unchanged
simulation prefixes.  It is not part of the sealed-clean kernel image, does not
alter the trusted base or the frozen manifests/metas, and is fenced as follows:

- every key binds the schema version, protocol, architecture, exact instruction
  bytes (SHA-256 + length) and semantics/decoder/environment/algorithm digests;
- entries live under an immutable task namespace `<root>/<mode>/task-<task_id>`
  with an identity file; entries are write-once and verified on load by
  recomputing the entry/payload hashes and the key from stored key material;
- capabilities/provenance are explicit (`generic-instruction-effect` /
  `approved-decoder`, `task-local-prefix-simulation` /
  `task-local-simulation`); prohibited target-certificate/obstruction/dev-hint/
  `Mont_help`/preloaded provenance is refused;
- `sealed` mode refuses cross-task scope, non-sealed scope reuse, shared
  namespaces and prohibited provenance; reuse within one sealed task remains
  permitted.

```sh
target/debug/instruction_sim_cache measure \
  --objects tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o \
            tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o \
  --workdir .bench/t1111165/measure --mode development \
  --task-id t11.116.5-measure --passes 2
```

The tool is not wired into the kernel proof path; the measured report is an
isolated cache hit/miss and equivalence check, not a kernel speedup claim.

## Content-addressed lemma cache and incremental re-checking (T11.116.6)

`native lemma_cache` is an **isolated** cache and incremental re-checking
layer for proved lemmas/obligations.  It is not part of the sealed-clean kernel
image, does not alter the trusted base or the frozen manifests/metas, and is
fenced as follows:

- every lemma key binds the exact canonical statement digest, formal
  semantics/type/definition context digests, the sorted dependency closure
  (dependency lemma keys or artifact identities), the axiom policy, the
  checker identity (`checker_id` + `checker_digest`) and the protocol/schema/
  algorithm version (`algorithm_version` + `algorithm_digest`); any change to
  any component is a miss with no fallback to an older key;
- entries live under an immutable task namespace `<root>/<mode>/task-<task_id>`
  with a verified `.namespace.json` identity file; entries are write-once 0444
  and verified on load by recomputing entry/payload hashes and the key from the
  stored key material;
- capability/provenance are explicit (`content-addressed-lemma` /
  `full-lemma-identity`; provenance source `local-recheck` in development/
  production and `sealed-task-local-recheck` in sealed mode); prohibited
  target-certificate/obstruction/dev-hint/`Mont_help`/preloaded provenance is
  refused in all modes;
- `sealed` mode requires the exact task-local namespace and refuses shared
  namespaces, non-sealed/cross-task scopes and a wrong sealed provenance source;
  task-local reuse within one sealed task remains permitted;
- `recheck` computes the reverse-reachable affected set from changed
  artifact/lemma ids, reuses only verified current-identity entries for
  unaffected nodes and revalidates affected nodes; `--admit-only` refuses
  affected nodes and current-key misses so invalidated cache entries cannot
  satisfy admission.

```sh
target/debug/lemma_cache context
target/debug/lemma_cache demo --workdir .bench/t1111166/demo_dev \
  --mode development --task-id t11.116.6-demo
```

The local re-checker is an isolated deterministic re-checker, not a HOL/kernel
invocation; the measured demo reports tool-level reuse counts and isolated wall
time, not a kernel speedup claim.

## Sealed-safe acceleration policy and adversarial suite (T11.116.10)

`research/sealed/acceleration-policy.json` is the machine-readable three-mode
policy (`development`, `production`, independent `sealed`) for the invariant
that acceleration may change speed only, never introduce information
unavailable under sealed policy.  It defines permitted cache content
(approved immutable kernel image, foundational builds, generic decoder
tables, task-local interning/factorisation), prohibited content (target
certificates, obstructions, dev hints, cross-task learned relationships,
prohibited theorem names, `Mont_help`/preloaded image, target-specific
proofs), explicit provenance/capabilities, immutable task-local namespaces and
the process/FD/temp/environment/cross-worker isolation boundary.

`native acceleration_policy` is the fail-closed validator/checker; it verifies
the policy against the committed `Mont_help` theorem-name table, the
sealed-clean allowlist/frozen manifests/metadata, the cache tool constants and
the server/driver/guard enforcement markers.  `tests/t11_131_8d_batch/acceleration_policy.rs`
is the permanent adversarial contamination suite (prohibited theorem names,
poisoned caches, modified manifests, inherited FDs, shared temp directories,
environment variables, cross-worker communication, cross-task cache entries,
`Mont_help`/preloaded image and sealed hits without valid provenance), plus the
cached-vs-uncached firing control.  No `src/**` change or image-pin change
occurred; the policy/checker/tests are an isolated enforcement layer.

```sh
target/debug/acceleration_policy validate
cargo test --offline --test t11_131_8d_python_test_batch acceleration_policy
target/debug/acceleration_policy firing-control \
  --workdir .bench/t11111610/firing --mode sealed --out /tmp/firing.json
```

## Limits

The XCII.721 639.580 s baseline includes ~600 s of development `Mont_help`
  helper replay (~31 s foundational environment).  `Mont_help` represents
  target-family relationships/search hints and is excluded from the sealed-clean
  image and refused by the sealed-clean capture path; this work accelerates the
  approved foundational environment startup, not development helper replay.
- Parent initialization is paid once per server session; acceleration across
  obligations requires using the same warm parent. Single requests are handled
  sequentially; a batch uses the bounded worker pool described above.
- Every heavy command runs under `tools/cap.sh`; the parent keeps the outer
  process cap (16G default).  Since T11.136.9 each fork-server child is placed
  in its own cgroup v2 directory with `memory.max` equal to the job's cap (or
  the per-worker default) and `memory.swap.max = 0`; the server root cgroup is
  additionally capped at the aggregate `memory_budget_mb`.  The RSS cap is
  enforced by the kernel cgroup, not by `RLIMIT_AS`, and setup/verification
  failure is fail-closed.  This is a per-server aggregate cgroup bound, not a
  system-wide cgroup claim (AGENTS §7a).
- The T11.116.4 measured demo uses sealed-clean decode/warm children for the
  serial-vs-parallel deterministic-digest isolation suite and two checked
  `arm.bignum_add` obligations for the real batch CLI demo; it makes no
  coverage, admission, reserve or soundness claim.
