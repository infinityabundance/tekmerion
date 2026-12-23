# 0041 — OpenTimestamps stamped snapshots and separate re-stamping (T11.136.4)

- **Status:** Accepted (process record; no coverage, reserve, admission, kernel,
  provenance, trusted-base or sealed-policy verdict is changed)
- **Date:** 2026-12-23
- **Task:** T11.136.4
- **Related:** `research/receipts/t11_136_4_6_10_ots_prereg_reachability.md`,
  `research/receipts/xcii753-ots-upgrades.md`

## Context

`ots_status --check` reports two historical OpenTimestamps anchors whose
embedded file digest does not match the current file at the anchor's target
path:

- `research/axis-a/sealed-reserve.json.ots` embeds
  `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`, the
  40-task reserve at commit `04e4555b93753e11b235977291c438145967c5d4`; the
  current active reserve has advanced to
  `8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba`.
- `research/sealed/reserve-populations-v4-eligibility.json.ots` embeds
  `5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9`, the
  eligibility report at commit `9ff36714fa263a1e18a9f8e13f3ae847037a9db9`; the
  current report is
  `e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed`.

Rewriting or deleting either `.ots` would destroy the historical evidence of
what was actually stamped, and editing the current target to match an old anchor
would falsify the later change.

## Decision

1. Every mismatched anchor with a recoverable historical stamped version is
   documented in `research/sealed/ots-snapshots/manifest.json` with the exact
   git commit, the anchored digest, the snapshot path, the snapshot digest and
   size, the current target digest, and an explicit statement that the current
   target does not match the anchor.
2. The exact stamped bytes are recovered from git history into read-only
   snapshot files under `research/sealed/ots-snapshots/`. The snapshot digest
   must equal the digest embedded in its `.ots` anchor. A native check,
   `ots_status --verify-snapshots` (and tests in
   `tests/t11_136_4_ots_snapshots.rs`), fails closed if a snapshot, anchor byte,
   manifest digest or current-target distinction is inconsistent.
3. Existing `.ots` files are never rewritten, re-anchored or deleted. Later
   changes to a target file require a new separately stamped file (a new file
   with its own `.ots` anchor and recorded digest); they must not be presented
   as matching an older anchor.
4. Neither mismatched target is a preregistration. `sealed-reserve.json` is the
   reserve manifest; `reserve-populations-v4-eligibility.json` is a derived
   eligibility report. Sealed preregistrations are the separately anchored
   `preregistration.json` files, which retain their own target-match status and
   are not changed by this decision. The current eligibility digest is pinned
   by the separate attempt-2 preregistration, which is itself stamped; the old
   eligibility anchor is not cited for the later digest.

## Scope and honesty

- No `.ots` file is edited or deleted; no sealed claim is upgraded.
- The check verifies snapshot-to-anchor equality and explicit distinction of
  current changed files. It does not claim the current files match the anchors.
- No `.py` file, protected path, OCaml work-in-progress or new dependency is
  touched.
