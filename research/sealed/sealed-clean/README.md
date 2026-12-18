# Sealed-clean kernel image and warm fork server (T11.116.3)

This directory holds the explicit allowlist and frozen manifests for the
sealed-clean HOL/kernel image, plus the decision record
`research/decisions/0011-sealed-clean-image-and-fork-server.md`.

## What the image is

The image is assembled **only** from `allowlist.json`:

- stamped HOL kernel/environment: `Hol_lib`, `Hol_loader`, `Bignum`
  (`.bench/hol-light-stamp3/hol_lib.cmxa`, `hol_lib.a`, sources/objects);
- approved machine semantics and generic tactics: `X25_prelude_arm` or
  `X25_prelude_x86`, `X25_defs`;
- approved generic definitions only: `X25_bignum_defs`.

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
python3 tools/sealed_clean_image.py audit \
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
tools/cap.sh --timeout 300 16G -- python3 tools/sealed_clean_capture.py \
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
`tools/sealed_clean_capture.py`.  Each obligation gets a fresh fork child
(closed inherited FDs, fresh 0700 scratch dir, plugin loaded in child only,
parent HOL state verified unchanged, scratch purged).

The driver refuses `--extra-module mont_help` / `dev_moduli` (only
`x25_bignum_defs` is allowed), checks every library file digest against the
frozen image, runs the existing `tools/library_trust_guard.py` (so a preloaded
Mont_help marker/Marshal library is refused without any dev opt-in), refuses
reachable upstream proof modules, and runs the same independent adjudicator as
`tools/sealed_capture.sh`.

## Live isolation/adversarial selftest

```sh
tools/cap.sh --timeout 600 16G -- python3 tools/sealed_clean_fork_selftest.py \
  --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t1111163/selftest --cap 16G --timeout 300
```

It checks warm child startup, distinct PIDs, open FDs = 0,1,2, parent process
group preservation (no `setsid`), COW cross-child isolation (child definition
and sentinel mutation not visible in parent or later child), scratch purge,
plugin SHA/token refusals, workdir freshness/mode refusals, frozen-image path
refusal, poisoned environment and tampered-manifest startup refusals, and that
the existing preloaded `Mont_help` trust fence still refuses its library.

## Limits

- The XCII.721 639.580 s baseline includes ~600 s of development `Mont_help`
  helper replay (~31 s foundational environment).  `Mont_help` represents
  target-family relationships/search hints and is excluded from the sealed-clean
  image and refused by the sealed-clean capture path; this work accelerates the
  approved foundational environment startup, not development helper replay.
- Parent initialization is paid once per server session; acceleration across
  obligations requires using the same warm parent (the server handles requests
  sequentially, one child at a time).
- Every heavy command runs under `tools/cap.sh`; `RLIMIT_AS` is per-process and
  aggregate tree memory is not capped (AGENTS §7a).
