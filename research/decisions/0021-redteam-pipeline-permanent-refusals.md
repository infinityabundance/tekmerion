# 0021 — Permanent pipeline red-team refusals (T11.117.13)

- **Status:** Accepted (tooling/refusal regression suite and minimal fail-closed
  fixes; no coverage, reserve, admission, kernel, soundness or OTS state is
  claimed or changed; no frozen-engine refreeze)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-19; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0021-redteam-pipeline-permanent-refusals.md`
- **Related artifacts:**
  `tools/redteam_pipeline.py`,
  `tests/test_redteam_pipeline.py`,
  `research/axis-a/redteam-pipeline.json`,
  `research/axis-a/redteam-pipeline.md`,
  `research/receipts/xcii761-redteam-pipeline-permanent-refusals.md`
- **Related decisions:** `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`,
  `research/decisions/0016-self-containment-admission-condition.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`

## Context

The pipeline has accumulated refusal machinery for malformed objects, spoofed
verdicts, helper-library injection, unsafe OCaml constructs, mismatched
conclusions, poisoned caches/manifests/environment state, and cross-worker
paths. T11.117.13 requires an adversarial suite that actually attempts false
acceptance through these surfaces and turns every refused attack into a
permanent regression check that must keep firing.

## Decision

1. **One deterministic red-team suite is the permanent refusal gate.**
   `tools/redteam_pipeline.py` (stdlib only, no network, temporary fixtures
   only) executes adversarial attacks across seven categories: malformed
   objects, spoofed specifications/transcripts, crafted helper libraries and
   injection, `Marshal`/unsafe payloads, mismatched conclusions, poisoned
   caches/manifests/frozen descriptor/environment state, and cross-worker
   paths. Each attack records its id, category, target surface, expected
   refusal, actual rc/outcome, refused flag, evidence excerpt and SHA-256.
   The suite exits non-zero if any attack is not refused.
2. **The report is generated and reproducible.** `--write` writes
   `research/axis-a/redteam-pipeline.json` and `.md`; `--check` recomputes the
   suite and requires byte-identical reports. The report states explicitly that
   these are tooling/refusal tests, not HOL kernel soundness proofs.
3. **Every refused attack is a permanent test.**
   `tests/test_redteam_pipeline.py` runs the suite in temporary fixtures and
   asserts all 109 attacks remain refused, all seven categories and required
   attack families are present, representative refusal reasons stay specific,
   the committed reports match `--check`, the run is deterministic across two
   in-process runs, and the report blobs stay under 8 MiB.
4. **Minimal fail-closed root-cause fixes for the gaps the red-team found.**
   - `tools/answer_version.py` refuses ambiguous multiple `===VERDICT===` lines,
     repeated fields within a verdict line, and duplicate/malformed JSON keys in
     adjudication evidence instead of letting a later value win.
   - `tools/answer_self_containment.py` refuses unsafe OCaml constructs
     (`Marshal`, `Obj`, `Dynlink`, toplevel `#use`/`#load`/`#require`/
     `#mod_use`/`#directory`) and non-UTF-8/NUL binary answer/query payloads.
   - `tools/evidence_dimensions.py` refuses duplicate `===VERDICT===` lines,
     duplicate `CheckedVerdict` lines and duplicate sealed-verdict banners.
   - `tools/sealed_clean_capture.py` validates task/identifier CLI fields,
     refuses prohibited or shadowing environment state (including `LD_PRELOAD`,
     `OCAMLPATH`, `FDS_*`, `MONT_HELP_*`, and PATH-shadowed toolchain binaries),
     refuses forbidden proof-tree paths for statement/answer/object, validates
     object bytes (ELF magic/class/endian/type/arch/header table bounds) and
     expected object digest before any library/compile/kernel step, and
     sanitizes compiler subprocess environments.
   - `tools/sealed_guard.sh` and `tools/sealed_jail.sh` refuse symlinked or
     resolved proof-source/forbidden-tree object, lemma and query paths while
     staying lexical/path-only (no content reads).
   - `tools/sealed_spend_gate.py` refuses object/query paths outside the
     repository root in addition to forbidden proof-tree paths.
   - `tools/sealed_clean_batch.py` resolves symlinks in descriptor path overlap
     checks so a worker path cannot alias another worker's path.
   - `tools/acceleration_policy.py` also refuses `FDS`/`FDS_HOME`/`FDS_PATH`
     environment variables.

## Limits

- No Rust/OCaml frozen-engine source, kernel image, OTS-anchored file,
  reserve ledger, coverage/evidence ledger, or existing sealed manifest/freeze
  attestation was modified; no refreeze was needed.
- The suite uses synthetic temporary fixtures only and never opens, lists or
  writes the repository's `.bench` proof trees; proof exposure remains 0 lines.
- The report and tests are tooling/refusal regressions. They are not kernel
  soundness proofs, admission decisions, or coverage/reserve claims.
