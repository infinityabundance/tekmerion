# TELOS.008 — durable, content-addressed acceptance receipts (and the env-var regression they caught)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Completes** the acceptance runner of `xcii`/`telos008-acceptance-runner.md` so a run yields
  evidence that can be **bound and re-verified**, not merely printed.

## The problem with raw-output digests

`--accept` printed `sha256=<digest of stdout+stderr>`, which varies run-to-run (the test harness
prints timing numbers). That cannot be bound as evidence. Fixed by emitting a **canonical receipt**
containing only the *facts*.

## What was added

- `acceptance_receipt_json(report, revision)` → `{"command","exit_code","id","revision","timed_out"}`
  (sorted keys, no timings, no raw output).
- `write_acceptance_receipt(path, report, revision)` → writes `encode(json) + "\n"`, returns the
  SHA-256 of the exact bytes.
- CLI `--receipt-out <path>` and `--revision <str>` (default `"unversioned"`; the revision is an
  **explicit** choice — see the regression below).
- 5 tests: five-key shape, file-digest binding, determinism, timeout recording, null exit code.

## Bind + verify (orchestrator, verbatim)

```
$ target/debug/obligations … --accept TELOS.001 --revision e7d11b2c… --receipt-out research/receipts/acceptance/telos001.accept.json
ACCEPT_OK TELOS.001 rc=0
ACCEPT_RECEIPT research/receipts/acceptance/telos001.accept.json sha256=d74cc88913cb9d82acbe365e0e8aa335b293154979c8fb2c93bda823db80b8fc
$ target/debug/obligations … --accept TELOS.002 --revision e7d11b2c… --receipt-out research/receipts/acceptance/telos002.accept.json
ACCEPT_RECEIPT research/receipts/acceptance/telos002.accept.json sha256=51474362f408e512843e8c12cf8f2ab3cafdabf0afd071af1ca068b46f1bdf44
$ sha256sum research/receipts/acceptance/*.json      # matches the CLI-reported digests

$ target/debug/obligations … --verify
EVIDENCE TELOS.001 OK research/receipts/acceptance/telos001.accept.json
EVIDENCE TELOS.002 OK research/receipts/acceptance/telos002.accept.json
VERIFY_OK
$ target/debug/obligations … --check
CHECK_OK
```

The two `SATISFIED` obligations now have **digest-bound** acceptance receipts (immutable 40-hex
commit revision + content digest), so `--verify` re-hashes the cited receipt and confirms it. This
is "established by a ran command whose receipt is content-bound", not "declared".

Determinism proven separately: two `--accept TELOS.001 --revision abc` runs produce byte-identical
receipts (`cmp` OK) with the same digest, while the raw-output digest differed — the receipt is the
stable artefact.

## Regression the config invariant caught (and the fix)

The first version read `TEKMERION_REVISION` from the environment. The existing unit test
`tools::config::tests::declared_binary_vars_match_the_source` **failed**: the binary read a
`TEKMERION_*` var that `src/tools/config.rs::ENV_VARS` does not declare. That invariant is correct —
it stops ambient variables from silently affecting what a run records. Fix: the revision is supplied
only by `--revision` (default `"unversioned"`); no env read. `tools::config` tests pass again.

This is a good example of the tooling policing itself: a convenience (env fallback) was refused by an
existing honesty invariant, and the honest design (explicit revision) won.

## Verification (orchestrator re-ran)

```
cargo clippy --offline --all-targets -- -D warnings     # clean
cargo test --offline --test obligations                 # 55 passed
cargo test --offline --lib tools::config                # 7 passed
cargo test --offline --all-targets                      # green
obligations … --verify                                  # VERIFY_OK (both acceptance receipts OK)
obligations … --check                                   # CHECK_OK
```

## Scope

- Only TELOS.001/.002 have bound acceptance receipts. The 41 OPEN and 189 `AWAITING_REVIEW` items
  still need recorded commands and receipts (TELOS.035).
- No coverage change: still 48/898.
