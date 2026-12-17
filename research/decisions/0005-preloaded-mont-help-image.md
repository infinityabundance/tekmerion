# 0005 — Preloaded Mont_help theorem image (trusted-base addition)

- **Status:** Accepted (development-corpus capture tooling; pinned deterministic
  image; no production engine or kernel change)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record
  drafted with agent assistance on 2026-12-17; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0005-preloaded-mont-help-image.md`
- **Related decisions:** `research/decisions/0002-constructor-development-without-human-proofs.md`
  (no human-proof consultation; development corpus from committed sources)
- **Related receipt:** `research/receipts/xcii706-montmul-preloaded-image.md`
  (implementation, determinism, before/after capture evidence)
- **Related artifacts:**
  `research/dev-corpus/mont/mont_help.image` (2,239,181 B, `sha256
  34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096`),
  `research/dev-corpus/mont/mont_help_image.semantics.txt`,
  `research/dev-corpus/mont/mont_help_image.digest`,
  `research/dev-corpus/mont/gen_mont_help_image.py`,
  `research/dev-corpus/mont/build_mont_help_image.sh`,
  `tests/test_mont_help_preloaded_image.py`

## Context

Each Montgomery development-corpus capture previously spent ~620 s of its
~650 s wall time at native-executable startup evaluating the committed
`Mont_help` module: 118 top-level `prove`/`TAUT` calls are re-run by the real
kernel on every capture.  The reviewer asked for a checkpoint/saved HOL Light
image so a capture drops to around a minute, without changing kernel semantics
or verdicts.

Process-checkpoint routes were probed and are unavailable on this host:
`dmtcp_launch`/`dmtcp_command` are not on `PATH` (the upstream
`make-checkpoint.sh` exits 1), and `/usr/bin/criu` (4.3.1) refuses with
`CRIU needs to have the CAP_SYS_ADMIN or the CAP_CHECKPOINT_RESTORE capability`
(rc=1).  The soundest available route is a deterministic marshaled image of the
pure HOL Light data values produced once by the real kernel from the committed
sources.

## Decision

1. **The preloaded image is a pinned trusted-base addition for the development
   corpus only.** `research/dev-corpus/mont/mont_help.image` is the deterministic
   OCaml `Marshal` encoding of the 118 exported theorem values
   (`name * Hol_lib.thm`), where `thm = Sequent of (term list * term) * int` and
   `term`/`hol_type` are pure ADTs with no closures.  The committed proof
   sources (`mont_telescopes.ml`, `mont_help_extra.ml`, `mont_help_widths.ml`)
   remain the origin: `gen_mont_help_image.py` emits a generator linked against
   the real compiled `Mont_help`; two independent full builds produced
   byte-identical images and semantic tables.  No input is read from `.bench/**`
   or from any human proof.

2. **The pin is the image SHA-256, recorded in two independent places.**
   `research/dev-corpus/mont/mont_help_image.digest` tracks the image bytes,
   semantics-table digest and committed input hashes.  The generated preloaded
   `mont_help.ml` embeds the same expected image SHA-256 and the image path, and
   `tools/sealed_capture.sh` (unchanged) already records the generated
   `mont_help.ml`/`.cmx`/`.cmi` hashes in every capture manifest.  The loader
   reads the image bytes, verifies SHA-256 before `Marshal.from_string`, and
   refuses any mismatch; a changed image therefore cannot silently produce a
   verdict.

3. **Kernel semantics and bindings are preserved; no axiom or kernel change.**
   The non-theorem definitions (`r_*`/`mont_*`/`mk_*` helpers and term
   constants) are the verbatim committed prefix of `mont_telescopes.ml`.  The
   loader checks the 118 unique theorem names and that every theorem's
   `stamp_of` axiom ids are a subset of the three basic axioms `{1,2,3}`; no
   `new_axiom` is introduced and no HOL Light kernel source/binary is modified.
   The generator's real-kernel semantic table (conclusion/hypothesis SHA-256 and
   axiom mask for all 118 theorems) is byte-identical to the table produced from
   the loaded image, and the width-4 sealed capture verdict is identical
   (`CheckedVerdict`, `hyp=0 frees=0 mask=[1,2,3]`, conclusion
   `30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb`).

4. **Trust implication and change control.**  Loading a marshaled theorem value
   bypasses kernel proof replay at module initialization; soundness therefore
   rests on (i) deterministic generation from committed sources by the real
   kernel, (ii) the pinned image digest, and (iii) the runtime digest and axiom
   mask guards.  Any change to the helper proof sources requires a new image,
   updated `mont_help_image.digest`, a full rebuild plus semantic-table check,
   and a fresh capture verification.  The unoptimized `build_mont_help.sh` path
   remains available for comparison.

5. **Scope and limits.**  This is development-corpus capture tooling only; it
   is not a production engine capability, not a sealed-population change and
   makes no coverage, synthesis or generalisation claim.  Only the width-4
   committed object/query/base answer was re-captured for before/after timing
   evidence in XCII.706.
