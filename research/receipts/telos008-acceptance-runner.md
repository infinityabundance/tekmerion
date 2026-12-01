# TELOS.008 / TELOS.036 — acceptance runner: establish by running, not declaring

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Addresses the review's central critique**: the registry validated *declarations* of completion
  rather than independently establishing it. This adds an **opt-in acceptance runner** that
  executes an obligation's recorded decisive command and reports the real result.

## What it does

`obligations --accept <id> [--accept-timeout <secs>]` runs the obligation's `verification_command`
through `timeout <secs> sh -c "<command>"`, captures stdout+stderr, hashes the bytes, and reports:

- `ACCEPT_OK <id> rc=0 sha256=<hex>` (exit 0), or
- `ACCEPT_FAIL <id> rc=<n> sha256=<hex>` (non-zero), or
- `ACCEPT_TIMEOUT <id>` (GNU `timeout` rc 124).

It refuses an empty command (`no verification_command (TELOS.008 acceptance)`) and **does not mutate
the registry** — the operator records the outcome. Seed commands were added:
TELOS.001 → `cargo test --offline --test episteme_import`; TELOS.002 → `cargo test --offline --test
obligations`.

## Establish: the two SATISFIED obligations were actually run (orchestrator, verbatim)

```
$ target/debug/obligations --registry research/obligations.json --accept TELOS.001
ACCEPT_RUN TELOS.001 :: cargo test --offline --test episteme_import
ACCEPT_OK TELOS.001 rc=0 sha256=a09bb7a13c11246a9aa7d44d3a9741d23b8fae2fcfae4a8899f765a4e48a3798

$ target/debug/obligations --registry research/obligations.json --accept TELOS.002
ACCEPT_RUN TELOS.002 :: cargo test --offline --test obligations
ACCEPT_OK TELOS.002 rc=0 sha256=a2fe0a8e8981e09b8440fc41fe70067888453867727ca31e85557f1af4db2c51
```

So the two `SATISFIED` records are now backed by a *ran* decisive command, not only a recorded label.

## Honest caveat discovered while running it

`output_sha256` is **not** a stable identity: the test harness prints timing figures, so the same
command yields a different digest on each run (the subagent's capture and the orchestrator's capture
differ). Therefore the **exit code is the decisive establishment fact**; the output digest is
informational. Binding a closure to the output digest would be unsound and is not done. If a stable
evidence identity is required, it must be the *command + exit code + toolchain revision*, not raw
stdout/stderr bytes.

## Verification (orchestrator re-ran)

```
$ cargo clippy --offline --all-targets -- -D warnings       # clean
$ cargo test --offline --test obligations                   # 50 passed (45 + 5 new)
$ target/debug/obligations … --accept TELOS.001             # ACCEPT_OK rc=0
$ target/debug/obligations … --accept TELOS.002             # ACCEPT_OK rc=0
$ target/debug/obligations … --check                        # CHECK_OK
$ cargo test --offline --test todo_inventory                # 13 passed
$ cargo test --offline --test episteme_import               # 18 passed
$ tools/cap.sh 12G -- cargo test --offline --all-targets    # green
```

Controls: `acceptance_runs_true_and_is_ok`, `acceptance_reports_nonzero_exit`,
`acceptance_times_out` (sleep 5 / timeout 1 → 124), `acceptance_refuses_empty_command`,
`seed_satisfied_obligations_have_verification_commands`.

## Trust boundary (explicit)

`--accept` executes a recorded shell command. A registry is therefore **trusted input**, exactly like
a `Makefile` or a CI script; run `--accept` only against a registry you trust. It is opt-in and does
not run during load/validate/check/verify.

## Scope — what remains

- Only TELOS.001/.002 have commands and were run. The 189 `AWAITING_REVIEW` items and the 41 OPEN
  TELOS items still need their decisive commands recorded and run before any disposition (TELOS.035).
- The runner does not yet write a signed receipt or bind evidence automatically; and, per the caveat,
  it must not bind to raw output bytes.
- No coverage change: still 48/898.
