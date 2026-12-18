# 0013 — Sealed-clean cold runner and private tomont-real re-close (T11.117.2)

- **Status:** Accepted (cold single-obligation sealed-clean capture path and
  private-corpus conformance; no new theorem, axiom, kernel, prelude, allowlist
  entry or image-freeze change; no new trusted-base theorem value)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-18; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0013-sealed-clean-cold-runner-and-private-tomont-reclose.md`
- **Related decisions:**
  `research/decisions/0011-sealed-clean-image-and-fork-server.md` (image,
  allowlist and preloaded-image fence; unchanged),
  `research/decisions/0012-bounded-parallel-sealed-batch.md` (fork server and
  batch endpoint; development-only for the reserve path),
  `research/decisions/0009-preloaded-image-trust-fence.md` (unchanged),
  `research/decisions/0010-raised-memory-cap-16gb.md` (16G heavy cap)
- **Related receipt:** `research/receipts/xcii727-sealed-clean-tomont-reclose.md`

## Context

T11.115.2 closed the three private `tomont-real` witnesses with the
development `sealed_capture.sh` path and an extra helper module
`dev_moduli_tomont_real`, which defined private copies of the NIST P-384 and
P-521 moduli.  The sealed-clean image deliberately excludes development helper
modules (`Mont_help`, `Dev_moduli`, private target modules), and the reserve
run must use the sealed-clean image and frozen digest cold.

The private queries' moduli are identical to the already-approved generic
definitions `p_384` and `p_521` in `X25_defs`, which is in the frozen
sealed-clean image.  Therefore no allowlist widening or new helper module is
needed: the private corpus can reference the approved constants directly.

## Decision

1. **No allowlist or image change.** `research/sealed/sealed-clean/` allowlist,
   manifests, metas and freeze digests are unchanged.  `Mont_help`,
   `Dev_moduli` and private/target modules remain refused; the preloaded-image
   trust guard is not weakened.  The frozen emitter manifest is unchanged
   (`src/**` untouched).

2. **Private tomont-real queries use approved `X25_defs` constants.** The
   generator emits `MOD p_384` / `MOD p_521`; the private
   `dev_moduli_tomont_real.ml` helper is removed.  Routine instructions, object
   bytes and object digests are unchanged.  The statement/query shape is the
   same shape the reserve targets use (`(2 EXP 64n * a) MOD p_384|p_521`).

3. **Cold single-obligation sealed-clean runner.** `tools/sealed_clean_cold_main.ml`
   is a standalone loader linked against the frozen image libraries and the
   committed pin module, compiled outside the image directory.  For each
   obligation it verifies the manifest SHA-256, file set/digests, prohibited
   module/file/token policy and plugin SHA/prohibited tokens, records the
   pre-plugin kernel-state fingerprint (constants/axioms/definitions counts and
   name/conclusion digests), loads the same per-obligation `.cmxs` plugin with
   `Dynlink`, and exits.  It has no fork, socket, batch or parent state.  The
   image freeze digest is unchanged.  `tools/sealed_clean_capture.py --mode cold`
   is the driver; `--mode fork` remains the development-only warm server path.

4. **Honest scope.** The three private witnesses are re-closed cold under the
   exact sealed-clean allowlist, plugin path and image freeze digest.  This
   establishes that the forward-Montgomery bridge and private queries run
   under the sealed-clean configuration; it spends no reserve id and makes no
   coverage, admission, synthesis or benchmark claim.  Hand-choice accounting
   remains templated/non-zero as recorded in the construction records.
