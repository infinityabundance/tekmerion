# TELOS.008 — content-bound evidence and continuing validity (`--verify`)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Obligation:** advances TELOS.008 (adversarial registry robustness), TELOS.015 (dependency /
  continuing validity) and TELOS.028 (SHA-256 evidence integrity).
- **Status:** implemented and green. `TELOS.008` and `TELOS.028` remain **open** (see Scope) — this
  receipt closes the content-binding core, not the whole obligation.

## What was added

- **Content-addressed evidence.** Each evidence entry may carry an optional `digest` (exactly 64
  lowercase hex SHA-256). Enforced at load (TELOS.008 rule 5b, format).
- **Closure must be bound.** A `SATISFIED` obligation must have at least one digest-bound evidence
  entry (rule 5b, structural). A `SATISFIED` resting only on digest-less citations is refused.
- **Continuing-validity check.** `verify_evidence(registry, root)` reads each digest-bound entry's
  file, hashes it with `tekmerion::tools::sha256::hex`, and reports `OK | MISSING | MISMATCH |
  UNBOUND`. A `SATISFIED` obligation is **stale** if a bound entry is missing/mismatched or if it has
  no bound `OK` evidence. This is the "a changed artefact invalidates the closure" property the
  obligation engine needs (TELOS.015/039).
- **CLI.** `obligations --registry <path> --verify [--root <dir>]` prints
  `EVIDENCE <id> <STATUS> <path>` per entry, then `VERIFY_OK` (exit 0) or `VERIFY_STALE n`
  (non-zero).
- **Strengthened SHA-256 vectors** (TELOS.028): added NIST two-block vectors and the
  padding/block-boundary cases (`a`×55, 56, 63, 64, 128). Expected values were cross-checked with an
  independent implementation (Python `hashlib`), not produced by the Rust code under test:

  ```
  55:  9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318
  56:  b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a
  63:  7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34
  64:  ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb
  128: 6836cf13bac400e9105071cd6af47084dfacad4e5e302c94bfed24e013afb73e
  ```

## Seed binding (real digests, receipts unedited)

- TELOS.001 evidence `research/receipts/telos001-episteme-repair.md` bound to
  `136321c1…6b77af`.
- TELOS.002 gains a bound evidence entry `research/receipts/telos002-obligation-registry.md` =
  `9eca1c6d…0fdb61`.

## Commands and results (re-run by the orchestrator, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test obligations
running 17 tests
test result: ok. 17 passed; 0 failed

$ cargo test --offline --lib tools::sha256
test result: ok. 3 passed; 0 failed

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --verify
EVIDENCE TELOS.001 OK research/receipts/telos001-episteme-repair.md
EVIDENCE TELOS.002 UNBOUND src/obligations.rs
EVIDENCE TELOS.002 UNBOUND src/bin/obligations.rs
EVIDENCE TELOS.002 UNBOUND tests/obligations.rs
EVIDENCE TELOS.002 UNBOUND research/obligations.json
EVIDENCE TELOS.002 OK research/receipts/telos002-obligation-registry.md
VERIFY_OK                       (exit 0)

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>
```

New controls (in `tests/obligations.rs`, all passing): `satisfied_without_digest_bound_evidence_is_
refused`, `an_evidence_digest_with_correct_bytes_verifies_ok`, `tampered_evidence_bytes_are_stale`,
`missing_evidence_file_is_stale`, `unbound_evidence_is_reported_not_fatal`,
`seed_registry_verifies_ok`.

## Scope — what remains open

- **TELOS.008** is *not* fully closed. Still unmechanised: "partial evidence presented as complete",
  "future-tense promise presented as execution", "unrelated reference carrying the same identifier",
  and dependency-digest propagation across the dependency graph (only per-entry file digests exist
  today).
- **TELOS.028** is advanced: vectors strengthened and cross-checked; still open are the *functional
  correspondence to the SHA-256 specification* (a formal obligation) and explicit separation of the
  digest implementation from its driver if that has not already been done.
- The registry remains a **standalone module**; folding it into Episteme/lifecycle (so it is not a
  second truth system) stays on the TELOS.015/.037 queue.
- No coverage change: still 48/898.
