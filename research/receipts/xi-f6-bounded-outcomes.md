# Receipt — XI.F.6: resource-bounded reference path with distinct outcomes

- **Date:** 2026-11-30
- **Branch:** `staging`
- **HEAD:** `deb06298d0d410d38e1bc6d5403c16c456f7d242`
- **Toolchain:** `cargo 1.98.0 (797e8a9bc 2026-08-05)`, `rustc 1.98.0 (88d9e12ae 2026-08-18)`
- **New code:** `src/native/bounded.rs` (library), `tests/native_bounded.rs` (14 integration tests).
- **Changed code:** `src/native/mod.rs` — two added lines only: `pub mod bounded;` and
  `pub use bounded::{evaluate, evaluate_certificate, Budget, Outcome};`.
- **Trusted checker:** unchanged. `check.rs`, `lrat.rs`, `cert.rs`, `bitblast.rs`, `logic.rs`
  are not modified. The new module only wraps `Certificate::parse` and `check` and classifies
  their answers.

## What was implemented

`src/native/bounded.rs` exposes:

- `Budget { max_steps, max_blob_bytes, max_lrat_lines }` — a declared structural envelope.
- `Outcome` — `#[non_exhaustive]`, deriving `Debug, Clone, PartialEq, Eq`, with the six variants
  `Accepted { theorem_digest, proposition }`, `Invalid { reason }`, `Unsupported { reason }`,
  `BudgetExhausted { spent, limit, resource }`, `IntegrityFailure { reason }`,
  `InternalFailure { reason }`.
- `evaluate(text, &Budget)` — parse + check, never panics outward.
- `evaluate_certificate(&Certificate, &Budget)` — same for a parsed certificate.
- `classify_result(Result<Theorem, Error>) -> Outcome` — the only producer of `Accepted` is
  `Ok(Theorem)`.
- `classify_error(&Error) -> Outcome` — an exhaustive match with **no wildcard arm**, over both
  `Error` and `LratError`. A new error variant cannot be classified by accident.
- `catch_panic(f) -> Result<T, Outcome>` — `catch_unwind` + `AssertUnwindSafe`; a caught panic
  becomes `Outcome::InternalFailure` and the process is not aborted.

The envelope is measured from the parsed certificate: `steps = cert.steps().len()`,
`blob_bytes = Σ blob.bytes().len()`, `lrat_lines = Σ b'\n'.count()` over blobs whose kind is
`BlobKind::Lrat`. The checks run in the fixed order `steps`, `blob_bytes`, `lrat_lines` and fire
only on a **strict** excess (the limit is inclusive). When an envelope fires, `check` is never
called.

`Outcome` is `#[non_exhaustive]`. Because an integration test is a separate crate and therefore
cannot write a wildcard-free `match` over a `#[non_exhaustive]` enum (E0004), the required
"adding a variant forces a test update" exhaustive match is a `#[cfg(test)]` unit test inside
`src/native/bounded.rs` (`every_outcome_variant_is_named_exactly_once`), which has no wildcard
arm. It runs in the library test target of the full suite. This is the only deviation from a
literal reading of the brief; the alternative (a wildcard in the integration test) would defeat
the purpose of the check.

## Outcome table (construct → outcome → why)

Every row is exercised by a test in `tests/native_bounded.rs`.

| construct | outcome | why |
|---|---|---|
| `add_comm_8.cert`, generous budget | `Accepted` | `check` returned `Ok(Theorem)`; digest and proposition equal `check(...).digest()` / `.render()` |
| `sub_add_64.cert`, generous budget | `Accepted` | same, on the 64-bit fixture |
| two-step valid certificate, `max_steps = 1` | `BudgetExhausted { spent: 2, limit: 1, resource: "steps" }` | step records strictly exceed the limit; `check` never runs |
| `add_comm_8.cert`, `max_blob_bytes = 1` | `BudgetExhausted { spent: 13393, limit: 1, resource: "blob_bytes" }` | blobs declare 4247 + 9146 bytes |
| `sub_add_64.cert`, `max_lrat_lines = 1` | `BudgetExhausted { spent: 1251, limit: 1, resource: "lrat_lines" }` | the LRAT payload has 1251 newlines |
| `add_comm_8.cert` with the last LRAT line's first hint digit changed (payload rebuilt, digests recomputed) | `Invalid` (`R-L07`, unknown clause 946) | the rewritten hint names no clause: a definite refutation by the checker. Asserted **not** `Unsupported` and **not** `BudgetExhausted` |
| `add_comm_8.cert` with LRAT body `1000000 1 0 -2 0` (CNF unchanged) | `Unsupported` (`R-L10`, `RatUnsupported`) | a negative hint asks for RAT, deliberately outside the trusted fragment. Asserted **not** `Invalid` |
| `add_comm_8.cert` with one hex digit of the declared CNF blob digest flipped | `IntegrityFailure` (`R-N33`, `BlobDigestMismatch`) | the payload is unchanged but the declaration no longer names it: tampering, not a failed derivation. Asserted **not** `Invalid` |
| `catch_panic(|| panic!("deliberate internal failure"))` | `InternalFailure` | the panic was caught; the process was not aborted. Asserted **not** `Invalid` and **not** `Accepted` |
| `"not a certificate"` | `Invalid` | missing trailing newline and bad magic; asserted never `Accepted` |
| the same input + budget twice | equal outcomes | determinism |
| `max_steps` exactly equal to the certificate's step count | `Accepted` | the limit is inclusive; only a strict excess fires |

`Invalid` means "this submission does not establish its claim"; it never means "the proposition
is false". The module documentation says this explicitly, and also states that
`BudgetExhausted` is a result (never a rejection or a retry), `Unsupported` is not a
counterexample, and `InternalFailure` is not a rejection.

## Commands run (verbatim) and outputs

All compiling/test commands ran through the cap wrapper, one at a time.

### `tools/cap.sh 12G -- cargo test --offline --test native_bounded`

```
Compiling tekmerion v0.3.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.34s
     Running tests/native_bounded.rs (target/debug/deps/native_bounded-bc78a5608c100dbe)

running 14 tests
test a_caught_panic_is_an_internal_failure ... ok
test classify_error_implements_the_required_mapping ... ok
test malformed_input_is_invalid_never_accepted ... ok
test blob_byte_budget_fires_before_checking ... ok
test corrupted_blob_digest_is_an_integrity_failure ... ok
test rat_hint_is_unsupported_not_invalid ... ok
test classify_result_accepts_only_a_derived_theorem ... ok
test an_exact_budget_is_admitted ... ok
test tampered_lrat_is_invalid_not_unsupported_or_over_budget ... ok
test lrat_line_budget_fires_before_checking ... ok
test step_budget_fires_before_checking ... ok
test accepted_matches_the_trusted_checker_on_add_comm_8 ... ok
test outcomes_are_deterministic ... ok
test accepted_matches_the_trusted_checker_on_sub_add_64 ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=3358889 rc=0 sampled_group_peak_rss_kb=26476 max_process_vmhwm_kb=123568
```

### `tools/cap.sh 12G -- cargo test --offline --test native`

Final lines (the full run lists 71 tests, all `ok`):

```
test tamper_flip_one_hint_is_rejected ... ok
test tamper_flip_one_hint_sign_is_rejected ... ok
test proves_add_comm_8_natively ... ok
test tamper_delete_a_clause_is_rejected ... ok
test tamper_lrat_unknown_literal_is_rejected ... ok
test tamper_lrat_trailing_garbage_is_rejected ... ok
test proves_sub_add_64_natively ... ok
test determinism_same_verdict_and_digest ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=3359059 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`

```
Checking tekmerion v0.3.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
cap.sh: group=3358999 rc=0 sampled_group_peak_rss_kb=76324 max_process_vmhwm_kb=51680
```

Clean: `rc=0`, no diagnostics.

### `tools/cap.sh 12G -- cargo test --offline` (full suite, run once after the above passed)

Final lines:

```

     Running tests/write_through.rs (target/debug/deps/write_through-01a7f76d87507ed5)

running 3 tests
test attempt_stream_is_complete_when_nothing_dropped ... ok
test exptrace_failure_write_through_and_attempt_stream ... ok
test exptrace_conversion_retention_scale ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s

   Doc-tests tekmerion

running 3 tests
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2965) - compile ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2955) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2892) - compile fail ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=3359173 rc=0 sampled_group_peak_rss_kb=201124 max_process_vmhwm_kb=191992
```

The library test target reports `170 passed; 0 failed`, including
`native::bounded::tests::every_outcome_variant_is_named_exactly_once`. Every other target reports
`0 failed`. The wrapper reports `rc=0`.

## Version and tree

```
$ git rev-parse HEAD
deb06298d0d410d38e1bc6d5403c16c456f7d242

$ cargo --version
cargo 1.98.0 (797e8a9bc 2026-08-05)

$ rustc --version
rustc 1.98.0 (88d9e12ae 2026-08-18)
```

```
$ git status --short
 M src/native/mod.rs
?? research/receipts/xi-f6-bounded-outcomes.md
?? src/native/bounded.rs
?? tests/native_bounded.rs
```

`Cargo.toml` sets no `panic` key, so the default unwind strategy applies and `catch_unwind`
works; the brief's premise was verified (`grep -n panic Cargo.toml` produced no match).
Nothing was committed and nothing was pushed.

## What this does NOT establish

- **Not a refinement proof of the Rust code.** The outcomes are a **classification of the
  existing checker's refusals**: `Accepted` is exactly `check` returning `Ok(Theorem)`, and the
  other five are categories of `check`'s and the parser's `Err` values plus the budget and panic
  paths. No theorem connects the Rust implementation to the abstract calculus; G3 remains open.
- **The budget is a declared structural envelope checked before the run, not a preemptive
  real-time limit.** It does not interrupt, preempt, or bound the wall-clock time or the memory of
  a running check, and it is not a timeout. A certificate inside the envelope can still be
  expensive; conversely, an envelope firing says nothing about the truth of the claim. There is
  no wall-clock timeout in this module.
- **The envelope is a byte/structure measurement, not a parse.** LRAT lines are counted as
  `b'\n'` occurrences; a large or malformed LRAT blob is charged before `check` sees it.
- **Panics are caught, not excluded.** `catch_unwind` converts a panic in parsing or checking
  into `InternalFailure`; it does not prove that the checker never panics. Under
  `panic = "abort"` it would not work, but this `Cargo.toml` does not set that.
- **Caught panics may still be reported by the runtime.** The module contains no printing and
  never replaces the process-wide panic hook (doing so would affect unrelated threads). The
  standard library's hook may write the caught panic message to stderr before unwinding is
  caught; that is runtime behaviour, not module output. `cargo test` captures it.
- **`Unsupported` covers exactly four constructs** (`RatUnsupported`, `UnknownRule`,
  `UnknownTermTag`, `UnsupportedCertificateVersion`). Other constructs outside the intended
  fragment that the checker refuses as malformed are classified `Invalid`; the mapping does not
  attempt to guess intent.
- **No CLI, process, or filesystem path is added.** This is a library entry point; it performs no
  I/O and adds no dependency, consistent with the trusted base's no-process guarantee.
- **No new receipts for the underlying checker.** The 71 existing native tests and their fixtures
  are unchanged and are cited, not re-derived, here.
