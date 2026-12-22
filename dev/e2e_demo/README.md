# `dev/e2e_demo` — end-to-end evidence lifecycle demonstration (development only)

This directory is **exploration-plane tooling**. It is not production code.

- It is **not imported** by the Tekmerion library, checker, compiler, emitter,
  adjudicator or any public API. Nothing under `src/**` references it.
- It adds **nothing** to `Cargo.toml`, the crate include list, or any build
  input. It is not compiled by `cargo` and is not part of a release.
- Its Python prototype (`demo.py`, `test_demo.py`) is retired in
  `research/rust-port-deletions.json`; the native Rust port is the
  `dev_e2e_demo` binary (`src/bin/dev_e2e_demo.rs`, `src/tools/dev_e2e_demo_demo.rs`)
  and invokes native tools only. The optional kernel re-check (`--with-kernel`)
  invokes the existing `tools/sealed_capture.sh` under `tools/cap.sh`; it is off
  by default and gated in the tests.
- It does **not** construct a proof, run a solver, or change any coverage.

## The boundary (explicit)

The demo demonstrates **invalidation and restoration of the existing accepted
x86 `bignum_madd` artifact** on a *copied* bundle. It does not construct a new
proof, produce a new kernel verdict, or change any coverage.

- The **pass** is the existing accepted artifact: `--check-bundle` and
  `--admit-observation` succeed on the real tracked bundle and the real bound
  observation record.
- The **failure** is a deliberately corrupted *copy*: one byte of the copied
  `object.o` is flipped and the real tools refuse it.
- The **repair** re-copies the original bytes from a pristine copy and the real
  tools accept again.
- The failure is recorded as a typed **`representation_mismatch`** in the real
  `dev/failure_store`. It is never dressed up as a refutation of the theorem:
  `logical_invalidity` is `false`, and the epistemic note says the accepted
  theorem about the original object is not refuted.

The demo does not modify the tracked evidence bytes, the committed failure store
contents, `Cargo.toml`, `TODO.md`, `README.md`/`CHANGELOG.md`, or any production
code. It writes only inside a temporary workspace, plus a `demo-log.json` there.

## Real components exercised

| component | how it is used |
|---|---|
| `research/evidence/x86.bignum_madd/` | the real bundle (`answer.answer`, `verdict.txt`, `object.o`, `statement.query.txt`, `sealed.transcript.xz`, `MANIFEST.json`); copied into the workspace, never edited in place |
| native `evidence_dimensions --check-bundle` (`src/bin/evidence_dimensions.rs`) | re-hashes every file against `MANIFEST.json` and binds artifact roles to their anchors |
| native `evidence_dimensions --admit-observation` (`src/bin/evidence_dimensions.rs`) | recomputes every component of the real `bound-observation/v1` record from the bytes it names and admits it |
| native `failure_store` (`src/tools/failure_store.rs`, `src/bin/failure_store.rs`) | content-addressed `FailureEvent` with typed outcome, classification, provenance, and `verify()` |
| `tools/sealed_capture.sh` + `tools/cap.sh` | optional real kernel re-check of the modified object under a `3G` address-space cap |

## The 16-step sequence

The demo performs these steps in order. "Real" means the step is driven by the
actual committed bytes or the actual tool; "orchestration" means the demo only
copies, hashes, records, or renders — it never simulates an outcome.

| # | step | real bytes / tool, or orchestration |
|---|---|---|
| 1 | locate the real bundle, observation record and tools | orchestration |
| 2 | create a temp workspace and copy the real bundle verbatim | real bytes (copy) |
| 3 | `--check-bundle` on the pristine copy; require `admitted 1` | **real tool** |
| 4 | `--admit-observation` on the real `observation.json`; require `admitted 1` | **real tool** |
| 5 | check the copied object digest equals the manifest anchor and the observation artifact digest | real bytes |
| 6 | snapshot the pre-defect state into the run record | orchestration |
| 7 | flip one byte of the copied `object.o` inside the ELF `.text`; record offset, old/new byte, old/new digest | real bytes |
| 8 | retain the modified object copy at `modified/object.o` | real bytes |
| 9 | `--check-bundle` on the modified copy; require a refusal (`evidence-bundle-file-sha256-mismatch:object.o`) | **real tool** |
| 10 | clone the real observation into a probe record whose `artifact.path` points at the modified copy | orchestration (input) |
| 11 | `--admit-observation` on the probe; require a refusal (`artifact:sha256-mismatch`) | **real tool** |
| 12 | (optional) `sealed_capture.sh` under `cap.sh 3G` on the modified object + original answer; require a refusal | **real tool** (opt-in) |
| 13 | write the immutable run record `demo-run.json` (what the event will bind) | orchestration |
| 14 | record the `FailureEvent` via the real store API; run `store.verify()` | **real store** |
| 15 | restore the original bytes from the pristine bundle; `--check-bundle` and `--admit-observation`; require `admitted 1` | **real tools** + real bytes |
| 16 | print the audit trail, write `demo-log.json`, exit `0` only if every expected real outcome occurred | orchestration |

Steps **3, 4, 9, 11, (12), 14, 15** are executed by the real tools; steps
**2, 5, 7, 8, 15** operate on real bytes; steps **1, 6, 10, 13, 16** are
orchestration. No step fabricates a result.

## The defect is a real byte change

`demo.controlled_flip` parses the ELF section headers, finds `.text`, and flips
its **first byte** with XOR `0xFF` (always a change): offset `64`, `0xf3 -> 0x0c`
for this object. Both digests are recomputed from the bytes on disk:

```
original 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
modified 38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
```

The refusal comes from the real tool's own recomputation, not a simulated
boolean.

## The failure event and its provenance (no self-reference)

An event cannot contain the hash of a log that contains the event id, so the demo
splits the record:

- `demo-run.json` is written *before* the event and is what the event's
  provenance binds (role `demo-log`). It is the immutable run record: the defect
  facts, the source digests and every step up to the failure.
- `demo-log.json` is written *after* the event and is the complete audit trail:
  it embeds `demo-run.json` and adds the failure event and the restoration.

The event's provenance binds `demo-run.json`, the pristine bytes, the modified
bytes, this demo script and the real observation record. `store.verify()` is run
over the temporary store and must report no problems.

The failure event classifies as:

- outcome `representation_mismatch` (`expected` = original object digest,
  `actual` = modified object digest),
- epistemic category `typed-residual`, `logical_invalidity = false`.

## Determinism

- The event's `recorded_at` is a fixed, caller-supplied date; no wall clock is
  read.
- The controlled byte flip is deterministic (first byte of `.text`).
- Tool output and argv are sanitised so the temporary workspace path becomes the
  literal token `<workspace>` before anything is hashed.
- The temporary store lives under the workspace with `repo_root = workspace`, so
  provenance digests recompute from real files.

Consequently two runs produce an identical `demo-log.json` apart from the single
`"workspace"` field and an identical content-addressed failure-event id.

## Commands

```sh
# Fast path (no kernel). Exits 0; writes demo-log.json into a temp workspace.
target/debug/dev_e2e_demo

# Keep the workspace and/or choose where to write the log.
target/debug/dev_e2e_demo --workspace /tmp/my-e2e --log /tmp/my-log.json

# Optional real kernel re-check, bounded by the mandatory 3G cap.
# Run the whole demo under cap.sh when requested:
tools/cap.sh --timeout 2400 3G -- target/debug/dev_e2e_demo --with-kernel

# Tests (fast path; the kernel test is skipped unless enabled).
cargo test --offline --test t11_131_8c_python_test_batch e2e_demo
TEKMERION_E2E_KERNEL=1 cargo test --offline --test t11_131_8c_python_test_batch e2e_demo
```

## Resources

- The default path runs no kernel and allocates nothing large.
- `--with-kernel` runs every heavy command through `tools/cap.sh` with a `3G`
  limit and a bounded timeout, one process at a time. Before enabling it, check
  `free -g` (the repository rule requires at least 3× the cap, i.e. ≥ 9 GiB
  available) and record it.

## What this does not claim

- No theorem is proved, refuted or re-verified for a new object. The pass is the
  existing accepted artifact.
- The modified object is refused; that is not a refutation of the theorem. The
  theorem is about the original object.
- No coverage, claim, proof, frozen file or production dependency changes.
- The failure store is written only inside the temporary workspace; the committed
  `research/failures` store is not touched.
