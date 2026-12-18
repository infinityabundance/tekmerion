# 0011 — Sealed-clean kernel image and warm fork server (T11.116.3)

- **Status:** Accepted (sealed-clean image allowlist and fork-server execution
  path; no new theorem, axiom, kernel or prelude change; no new trusted-base
  theorem value)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record
  drafted with agent assistance on 2026-12-18; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0011-sealed-clean-image-and-fork-server.md`
- **Related decisions:**
  `research/decisions/0005-preloaded-mont-help-image.md` (development-only
  marshaled image; not used here),
  `research/decisions/0009-preloaded-image-trust-fence.md` (trust fence;
  unchanged and preserved),
  `research/decisions/0010-raised-memory-cap-16gb.md` (16G heavy cap)
- **Related receipt:** `research/receipts/xcii722-sealed-clean-image-fork-server.md`
- **Related artifacts:**
  `research/sealed/sealed-clean/allowlist.json`,
  `research/sealed/sealed-clean/manifest.arm.json`,
  `research/sealed/sealed-clean/manifest.x86.json`,
  `research/sealed/sealed-clean/meta.arm.ml`,
  `research/sealed/sealed-clean/meta.x86.ml`,
  `tools/sealed_clean_image.py`, `tools/build_sealed_clean_image.sh`,
  `tools/sealed_clean_fork_server.ml`, `tools/sealed_clean_capture.py`,
  `tools/sealed_clean_fork_selftest.py`, `tests/test_sealed_clean_image.py`

## Context

The XCII.721 profiling receipt measured helper/kernel initialization at
639.580 s of a 654 s kernel check (97.7%), dominated by real-kernel replay of
the development `Mont_help` helper module (~620 s) plus the approved
foundational environment (`Hol_lib`/`X25_prelude_*`/`X25_defs`, ~31 s).  The
development-only preloaded `Mont_help` image is forbidden in sealed mode
(decisions 0005/0009), and sealed mode must never load it.

Two distinct costs were conflated in that baseline:

1. **Foundational environment initialization** (~31 s): the stamped HOL kernel
   plus the approved machine-semantics/generic-tactic prelude and definitions.
   This is the same allowlisted environment for every sealed obligation of an
   architecture.
2. **Target/development helper replay** (~600 s): `Mont_help` and
   `Dev_moduli` are development-corpus helper modules (target-family proofs
   and relationships/search hints).  They are not foundational, must not be in
   a sealed-clean image, and remain kernel-replayed only when a development
   capture explicitly uses them (never in sealed-clean mode).

## Decision

1. **The sealed-clean image is assembled from an explicit allowlist only.**
   `research/sealed/sealed-clean/allowlist.json` names the stamped HOL kernel
   files/modules (`Hol_lib`, `Hol_loader`, `Bignum`), the approved machine
   semantics and generic tactics (`X25_prelude_arm` or `X25_prelude_x86`,
   `X25_defs`) and the approved generic definitions (`X25_bignum_defs`).  The
   builder (`tools/sealed_clean_image.py` + `tools/build_sealed_clean_image.sh`)
   copies only those files into the frozen image directory and refuses any
   file not named by the allowlist, any prohibited file name (`Mont_help`,
   `Dev_moduli`, preloaded markers, target modules) and any prohibited token in
   the allowlisted library sources.  The image is never produced by deleting
   theorems or modules from a development session, and it never contains
   target-specific proofs, relationships or search hints.

2. **Deterministic closure and pre-evaluation freeze.**  The image manifest
   records every external kernel/library input digest and size, the image file
   digests, the `ocamlobjinfo` dependency closure (module CRCs and
   imported/implemented modules) and the toolchain identity.  `freeze_digest`
   is the SHA-256 of the canonical manifest before any obligation is evaluated;
   the generated meta module pins the manifest SHA-256, freeze digest and every
   allowed image file digest.  The frozen manifests and metas for both
   architectures are committed under `research/sealed/sealed-clean/`;
   independent double builds produced byte-identical manifests, metas and
   image files (receipt XCII.722).  Any allowlist/library/server change
   requires a new manifest/freeze digest, an audit and a fresh receipt.

3. **Kernel replay semantics and trusted base are preserved.**  No theorem
   value is marshaled.  The image executable links the existing frozen
   `hol_lib.cmxa`, approved prelude and definitions; their top-level proof
   initialization is executed by the real kernel in the parent process.  No
   `new_axiom`, kernel source/binary change, proof-source change or new trusted
   theorem value is introduced; the existing `research/sealed/frozen.json`
   pins remain the trusted identity.  The existing preloaded-image trust guard
   (`tools/library_trust_guard.py`, decision 0009) is not weakened: it still
   refuses any library carrying the preloaded marker/token, `Marshal.from_string`
   or a dev preloaded-image marker file, and it accepts the sealed-clean image
   library directory because it contains no preloaded marker and no Marshal
   loader.  `tools/sealed_clean_image.py audit` independently verifies the
   frozen digests, exact file set, allowlist/prohibited-token policy and the
   existing guard result.

4. **Warm single-threaded fork server with copy-on-write children.**
   `tools/sealed_clean_fork_server.ml` is linked into the image executable.
   It verifies the manifest/freeze digest and every image file at startup,
   refuses prohibited environment variables/values and closes inherited
   descriptors above stdin/stdout/stderr, then binds a 0600 Unix socket.  It
   handles one request at a time in a single-threaded parent.  For each
   obligation the parent `fork()`s exactly one fresh child (copy-on-write,
   never `setsid`), which closes all inherited descriptors, `chdir`s into a
   fresh empty 0700 scratch directory, loads the per-obligation native plugin
   with `Dynlink` **in the child only**, and exits.  The parent never loads a
   plugin, waits for the child, purges the scratch directory, and verifies
   that its own HOL constants/axioms/definitions counts and module sentinel are
   unchanged.  Each child has no cross-worker channel or shared temp directory;
   a child's definitions/mutations are not visible in the parent or in any
   later child.  A non-fresh, non-0700, wrong-owner or frozen-image path is
   refused.

5. **Per-obligation plugins preserve the generated `sealed.ml` pipeline.**
   `tools/sealed_clean_capture.py` generates the same sealed proof body as
   `tools/sealed_capture.sh` (machine-code definition from the ELF, execution
   constructor, goal from the specification statement, candidate tactic,
   structured verdict producer and independent adjudicator), compiles it as a
   `.cmxs` plugin against the frozen image library, and sends a request to the
   server.  It checks the existing library trust guard, refuses any
   `--extra-module` outside the sealed-clean allowlist (`X25_bignum_defs`
   only; `Mont_help`/`Dev_moduli` are always refused), refuses a non-matching
   library digest, and keeps the existing expected/object/answer/adjudicator
   gates.  The plugin's SHA-256 is verified by parent and child, and prohibited
   plugin tokens (preloaded marker, `Marshal.from_string`, Mont_help image
   names) are refused before loading.

6. **Honest scope of acceleration and limits.**
   - The parent pays the approved foundational environment initialization
     once per server session; subsequent fresh children avoid that cost
     (measured in XCII.722: parent ready wall ~32.0 s; warm trivial child
     ~0.0026 s; warm decode+plugin child ~0.45 s).  For a single obligation
     total wall is not reduced (parent init is still paid once); acceleration
     is amortized across obligations served by the same warm parent.
   - The XCII.721 639.580 s includes ~600 s of `Mont_help` development-helper
     replay.  `Mont_help`/`Dev_moduli` are target-family relationships/search
     hints and are explicitly excluded from the sealed-clean image and refused
     in sealed-clean capture mode.  Therefore sealed-clean mode does **not**
     accelerate the development-corpus width-4 `Mont_help` capture; that path
     remains development-only kernel replay and cannot be moved into a sealed
     image without violating decision 0009 and requirement 1.
   - The fork-server path is bounded by the same `tools/cap.sh` per-process
     memory cap and process-group timeout (children stay in the parent's
     process group; no `setsid`).  `RLIMIT_AS` is per-process and aggregate
     tree memory is not capped (AGENTS §7a); requests are sequential so at
     most one child runs at a time.
   - The executable binary (not committed; `.bench` git-ignored) is built
     deterministically from the committed/frozen inputs; the committed
     manifests/metas and image files are byte-identical across independent
     builds.  No coverage, admission, reserve, synthesis or generalisation
     claim is made; no reserve or coverage spend occurred.
