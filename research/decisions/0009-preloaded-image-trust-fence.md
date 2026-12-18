# 0009 — Trust fence for the preloaded `Mont_help` image (development-only image path)

- **Status:** Accepted (enforceable capture-path fence, development-only opt-in,
  kernel-replay path unchanged, periodic full-replay firing control)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record
  drafted with agent assistance on 2026-12-18; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0009-preloaded-image-trust-fence.md`
- **Related decisions:** `research/decisions/0005-preloaded-mont-help-image.md`
  (the original preloaded-image decision; this record adds the enforceable
  trust fence around it), `research/decisions/0002-constructor-development-without-human-proofs.md`
- **Related receipt:** `research/receipts/xcii717-preloaded-image-trust-fence.md`
- **Related artifacts:**
  `research/dev-corpus/mont/gen_mont_help_image.py`,
  `research/dev-corpus/mont/build_mont_help_image.sh`,
  `research/dev-corpus/mont/build_mont_help.sh`,
  `research/dev-corpus/mont/check_mont_help_image_replay.sh`,
  `research/dev-corpus/mont/sealed-manifest.json`,
  `tools/library_trust_guard.py`, `tools/sealed_capture.sh`,
  `tests/test_mont_help_preloaded_image.py`,
  `tests/xcii232_lint_gate.rs`

## Context

Decision 0005 pinned a deterministic OCaml `Marshal` image of the 118
`Mont_help` theorem values and kept the ~13.6× wall-time reduction for matched
Montgomery development-corpus captures (643.404 s baseline → 47.366 s
preloaded, XCII.706).  Unmarshaling a `thm` value bypasses LCF/kernel proof
replay at module initialization — the same trust class as `Obj.magic`.  That
is acceptable only for development-corpus timing work.  A verdict that is
admitted, sealed, reserve, or tied to the official evaluator must rest on
helper theorems elaborated by the real kernel, never on the preloaded image.

## Decision

1. **Unmistakable marker on the preloaded module and library.**
   The generated preloaded `mont_help.ml` now defines
   `let tekmerion_preloaded_image_marker = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";;`
   and carries the marker in its header comment.  The preloaded library
   written by `build_mont_help_image.sh` also carries the marker file
   `TEKMERION_PRELOADED_IMAGE_MARKER`
   (`format=tekmerion-preloaded-image-marker/v1`, `kernel_replay=no`,
   `image_sha256=<pin>`, `theorem_count=118`).  The real kernel-replay library
   built by `build_mont_help.sh` and the `real_lib/` produced by a full
   `build_mont_help_image.sh` run carry neither the marker constant nor the
   marker file, and both scripts fail if a marker or `Marshal.from_string`
   appears in the real/replay source.

2. **Default-deny guard in the sealed/official capture path.**
   `tools/sealed_capture.sh` calls `tools/library_trust_guard.py` before any
   compile or kernel run (including `--plan-only` and `--derive-expected`).
   The guard refuses with exit status 3 and an explicit `sealed: refused:`
   line when the library carries a preloaded marker file, the marker token in
   a `.ml`/`.cmx`/`.cmi`/small artifact, or `Marshal.from_string` in a
   top-level/extra-module `.ml` loader.  This applies to every normal
   sealed/admitted/official-evaluator/reserve capture through the standard
   capture path, and it runs before any manifest/digest check can allow a
   verdict.  Existing sealed-manifest, proof-reachability, expected-digest,
   object-digest, `--answer` binding, and adjudicator gates are unchanged.

3. **Narrow development-corpus opt-in only.**
   `--allow-preloaded-image-dev-corpus` is the only way to admit a marked
   image, and it is accepted only when all of the following hold:
   the object and statement resolve under `research/dev-corpus/`; the
   supplied sealed manifest resolves under `research/dev-corpus/` and lists the
   task with matching `object_path` and `statement_path` (or `query`), both
   under `research/dev-corpus/`; the task is not any benchmark id from
   `research/axis-a/coverage.csv` or the sealed target/harness/reserve
   manifests; and the benchmark/reserve id sources are readable (otherwise the
   opt-in fails closed).  Any failure is a refusal (exit 3), never a silent
   fallback to the image.  A marked library is refused even for a dev task
   without the explicit opt-in.

4. **Replay remains the trusted path for any non-development verdict.**
   `build_mont_help.sh` and the `real_lib/` of
   `build_mont_help_image.sh <OUT>` compile the committed proof sources
   (`mont_telescopes.ml`, `mont_help_extra.ml`, `mont_help_widths.ml`) with
   the real kernel and carry no preloaded marker; the guard accepts them
   without any opt-in.  Any admitted, sealed, reserve, or official-evaluator
   capture must use such a replay library; the preloaded image is never used
   for such a verdict.  The 13.6× speed-up is scoped to development-corpus
   sweeps only and is not a production/evaluator capability.

5. **Periodic full-replay firing control for the image itself.**
   `research/dev-corpus/mont/check_mont_help_image_replay.sh` regenerates the
   image and real-kernel semantic table from committed helper sources with no
   `--use-image` path, through `build_mont_help_image.sh` and `tools/cap.sh`
   (one heavy process at a time), and compares the regenerated image bytes,
   regenerated real semantic table, and digest pins against the committed
   `mont_help.image`, `mont_help_image.semantics.txt`, and
   `mont_help_image.digest`.  Any mismatch, missing file, or marker drift fails
   closed with `MONT_HELP_REPLAY_CHECK_FAIL`.  `--compare-only <image>
   <semantics>` exercises the same comparison without a kernel run for unit
   tests.  This is a mismatch/firing control, not a soundness proof of the
   marshaled values: it shows that the pinned image and table still equal a
   fresh real-kernel elaboration of the committed sources.

6. **Limits and honesty.**
   - The guard is a lexical/marker fence over the in-repo capture path; it does
     not inspect OCaml closures or prove that an unmarked binary has no
     `Marshal` use.  An adversary able to modify the library and omit the
     marker is outside this fence; the capture manifest hashes and the
     explicit marker/loader detection are the enforceable controls here.
   - The official evaluator itself is external (`.bench/s2n-bignum-bench`) and
     does not take `--library-dir`/`--extra-module` from this repository; the
     in-repo official-evaluator/admission capture route (`tools/sealed_capture.sh`
     callers, `tools/re_adjudicate.py`) is fenced,
     and the evaluator receives answers only, never the preloaded helper image.
   - The full-replay control costs ~623 s (one real kernel load) plus the
     preloaded comparison; it is a periodic control, not a per-capture step.
   - No kernel, axiom, proof source, image byte, semantic table, coverage,
     admission, synthesis, or generalisation claim is changed.  The image
     remains development helper data only (decision 0005).
