# 0034 — Refreeze `research/sealed/frozen.json` after the T11.130 `libc` lock update

- **Status:** Accepted (data refresh of a recorded freeze; no engine binary,
  toolchain, schema, trusted base, or verdict-path change)
- **Date:** 2026-12-22
- **Author:** T11.131.8 suite-fixes subagent under the orchestrator brief
- **Decision record:** `research/decisions/0034-refreeze-frozen-after-libc-lock-update.md`
- **Related:**
  - `research/receipts/t11_131_8_suite_fixes.md`
  - `research/receipts/t11_131_8_suite_fixes-measurements/freeze_diff_before_after.txt`
  - `research/receipts/t11_131_8_suite_fixes-measurements/refreeze.txt`
  - `research/receipts/t11_131_8_suite_fixes-measurements/frozen_before_after.txt`

## Context

T11.130 added the direct `libc` dependency to `Cargo.toml` and `Cargo.lock`.
The committed `research/sealed/frozen.json` still recorded the pre-T11.130
`Cargo.lock` pin:

- recorded: `bytes=2392`, sha256
  `781ef65a3df82b5a15f9ab612714d844a743b6d22474e208afc698923a5e8859`
- current: `bytes=2401`, sha256
  `9a4576153e136756264971d3834a2b33d4da7197d48970681017f03909aadcc0`

Running the native freezer into a temporary path
(`/tmp/frozen_now.json`) and diffing it against the committed
`research/sealed/frozen.json` showed exactly two changed leaves:
`cargo_lock.bytes` and `cargo_lock.sha256`. Every other field, including the
engine binary digests, kernel library digests, HOL library digests,
`manifest_sha256`, and toolchain versions, was byte-identical. The committed
`frozen.json` therefore failed the deterministic-freeze check
(`tests/xcii228_sealed_freeze.rs::the_freeze_is_deterministic`) against the
current tree.

## Decision

1. **Refreeze the committed file with the native freezer.** Run
   `target/debug/freeze_sealed_engine --out research/sealed/frozen.json` (the
   native port of `tools/freeze_sealed_engine.py`, unchanged output format).
   The resulting file is byte-identical to the temporary generation
   (`cmp /tmp/frozen_now.json research/sealed/frozen.json` returned 0).
2. **Record the new file digest and the unchanged internals.**
   - old `research/sealed/frozen.json` file sha256:
     `cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6`
   - new `research/sealed/frozen.json` file sha256:
     `ce40796c24d54f8d45d1311451dd4b9d1f92fed327fceb3725dae58726f332a0`
   - `manifest_sha256` unchanged:
     `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`
   - engine binaries unchanged: `emit` sha256
     `70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f`,
     `emit_x86` sha256
     `80f7a098dafdd687d13693207f61412f0db94643567c007d61bcaaeaeb30225e`
   - toolchain unchanged: `rustc 1.98.0 (88d9e12ae 2026-08-18)`, OCaml `5.4.0`.
3. **Update only live fixtures/tests that pin the old file digest or the stale
   lock fields**, and do not rewrite historical receipts or historical sealed
   artifacts:
   - `tests/fixtures/t11_131_7h/xcii703.json`
   - `tests/fixtures/t11_131_7h/cli_refusals.json`
   - any dependent live fixture in the `t11_131_2b` parity fixtures whose
     expected output embeds the pre-refreeze `frozen.json` authenticity result
     (recorded in the T11.131.8 receipt).
   Historical receipts and the historical `current_live_sha256` observations
   under `research/sealed/reserve3/attempt2/reexecution/` remain unchanged.

## Consequences

- `research/sealed/frozen.json` authenticates against the current tree and the
  deterministic-freeze test passes. No engine binary, kernel script, HOL
  library, toolchain, dependency closure member, or `manifest_sha256` changed;
  only the `Cargo.lock` pin moved to the lock already committed at HEAD.
- The frozen census `research/axis-a/current-emission.csv` is **not** rewritten:
  its recorded emitter source identity remains stale relative to the current
  Rust source tree, so the fail-closed `currently_reproducible` census stays
  `yes=0 no=46 unknown=233` until a real re-emission refresh. Refreezing the
  freeze document does not fabricate emission reproducibility.
- No `.py` file, protected proof/answer path, or
  `research/axis-a/proof-consultations.jsonl` is touched.
