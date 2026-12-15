# XCII.651 — align the Rust native checker/parser with the Lean model on the three XCII.627 divergences

## 0. Scope and resource record

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch/commit at dispatch: `staging`, `9695f5c` (working tree clean at dispatch).
- No commit, push, tag, branch switch, or new branch was performed.
- No network was used.
- One heavy command was run at a time, all through `tools/cap.sh`.
- Resource check before work (`free -g`, `df -h .`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          28          85           0          12          96
Swap:            125          70          55
/dev/nvme0n1p1  1.3T  1.2T   50G  97% /mnt/1tb_kingston
```

- Limits: `12G` cap for every cargo/test/clippy invocation; `cargo` offline only.
- Historical receipt `research/receipts/xcii627-rust-refinement.md` was read but not modified.

## 1. The three witnesses and exact before/after evidence

The witnesses are the three defects named in XCII.627 §6.3 and pinned by
`tests/xcii627_refinement.rs`:

1. **forward premise reference** — step `1` (`sym 2`) names step `2` (`refl`), which
   Rust's Kahn order resolves as `[2, 1]` while Lean `Ale04.checkedB` checks the
   ascending-id prefix and refuses because premise `2` is not in the prefix.
2. **LRAT trailing space** — `... 0 \n`; Rust's streaming splitter accepted it while
   `G2.parseFile` / `fieldsOn SP` rejects the empty trailing field.
3. **empty LRAT deletion** — `d 0`; Rust's `parse_ids` returned an empty list and
   treated it as a no-op while `G2.parseDel` refuses an empty id list.

### Before fix

Command (verbatim):

```text
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii627_refinement -- --nocapture
```

Verbatim result:

```text
Compiling tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 3.74s
     Running tests/xcii627_refinement.rs (target/debug/deps/xcii627_refinement-f2ee24e0f37df3ad)

running 2 tests
test boundary_witnesses_accepted_by_rust_rejected_by_lean_model ... ok
test committed_fixtures_match_the_lean_check_str_statements ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=7163 rc=0 sampled_group_peak_rss_kb=8127552 max_process_vmhwm_kb=1163488
```

The old test body asserted `check(...).is_ok()` for all three constructed witnesses
(and `check_lrat(...).is_ok()` for the direct trailing-space and `d 0` witnesses), so
its passing is the pre-fix ACCEPT evidence.

### After fix

Command (verbatim):

```text
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii627_refinement -- --nocapture
```

Verbatim result:

```text
Blocking waiting for file lock on build directory
   Compiling tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 24s
     Running tests/xcii627_refinement.rs (target/debug/deps/xcii627_refinement-f2ee24e0f37df3ad)

running 2 tests
forward reference (rust): REJECT: R-N28: dangling step reference 2
lrat trailing space (rust): REJECT: R-N52: R-L01: line 1: empty field
lrat empty deletion (rust): REJECT: R-N52: R-L01: line 1: empty deletion list
test boundary_witnesses_rejected_by_rust_and_lean_model ... ok
test committed_fixtures_match_the_lean_check_str_statements ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=8967 rc=0 sampled_group_peak_rss_kb=8823532 max_process_vmhwm_kb=5231696
```

The updated test also checks:

- a valid backward premise reference (`refl` at id 1, `sym` at id 2 using premise 1)
  is still accepted and returns the expected proposition;
- direct `check_lrat` on the one-clause CNF `[[]]`: canonical `2 0 1 0\n` is still
  accepted, while `2 0 1 0 \n` and `d 0\n2 0 1 0\n` are rejected;
- a non-empty deletion list (`4 1 0 3 1 0\nd 1 0\n5 0 4 3 2 0\n` on the 3-clause
  small CNF) is still accepted.

## 2. Changes

### `src/native/lrat.rs`

- `token` now rejects a remainder ending in `' '` with
  `LratError::Malformed { detail: "empty field" }`, closing the streaming
  splitter's trailing-space blind spot (`fieldsOn SP` rejects leading, trailing and
  doubled separators; leading/doubled were already caught at `i == 0`).
- `parse_ids` now rejects an empty deletion terminator (`d 0` and `<id> d 0`) with
  `LratError::Malformed { detail: "empty deletion list" }`, matching `G2.parseDel`'s
  non-empty requirement. Additions with an empty clause (`id 0 hints 0`) remain
  allowed.

### `src/native/check.rs`

- After applying each step's rule in Kahn order, `check` enforces the Lean
  `Ale04.checkedB` prefix invariant: `premise id < step id` (equivalently, the
  premise is in the ascending-id prefix). Step ids are unique and ascending, so this
  is exact. A forward reference now returns `Error::DanglingRef(p)`; the acyclic
  forward witness is rejected.
- The ordering check runs after `apply_rule` so existing rule diagnostics are
  unchanged. In particular, `tests/native.rs::refl_sym_trans_congr_are_sound_and_checked`
  constructs a structurally valid forward-ref certificate whose rule also fails and
  still receives `Error::RuleMismatch` as before. `Certificate::topological_order`
  remains the cycle/order primitive; the Lean-compatible restriction is enforced by
  the checker.

### `tests/xcii627_refinement.rs`

- Renamed/replaced the old "accepted by Rust" witness test with
  `boundary_witnesses_rejected_by_rust_and_lean_model`, asserting explicit REJECT
  errors for all three witnesses (and the direct LRAT witnesses), plus valid
  backward-reference and non-empty-deletion controls. The previous three known
  divergences are now zero.

### Files changed (`git --no-optional-locks diff --stat`)

```text
 src/native/check.rs         | 11 +++++++++
 src/native/lrat.rs          | 16 ++++++++++++
 tests/xcii627_refinement.rs | 88 +++++++++++++++++++++++++++++++++++++++++++----------------------
 3 files changed, 86 insertions(+), 29 deletions(-)
```

Changed file paths:

- `src/native/check.rs`
- `src/native/lrat.rs`
- `tests/xcii627_refinement.rs`
- `research/receipts/xcii651-rust-checker-alignment.md` (this receipt)

`verification/tnps/README.md` was **not** changed: it describes the abstract
`Tnps.lean` / G4 scope and states G2/G3 remain open, which is still true; it does not
state the old status of these three divergences. The historical XCII.627 receipt is
immutable and was not edited.

## 3. Audit of existing tests, fixtures and benchmark/answer paths

- The only committed certificate fixtures are
  `tests/fixtures/native/add_comm_8.cert` and `sub_add_64.cert`, each with a single
  `bitblast` step (no premises) and canonical LRAT payloads. Scan of their LRAT files:

```text
tests/fixtures/native/add_comm_8.lrat lines 208 trailing_space_lines 0 double_space 0 leading 0 empty_del 0
tests/fixtures/native/sub_add_64.lrat lines 1251 trailing_space_lines 0 double_space 0 leading 0 empty_del 0
```

- No `.cert` fixture exists outside those two (excluding git-ignored `.bench/` and
  `target/`). No certificate/answer fixture under `research/` contains a native
  certificate (`grep` for `step 0 bitblast` / `blob lrat` found none).
- No valid existing test or fixture legally uses a forward premise reference,
  trailing LRAT space, or empty LRAT deletion. `tests/native.rs` has one negative
  test that constructs a forward reference and expects `RuleMismatch`; that
  diagnostic is preserved by the ordering-check placement described above.
- Benchmark ledger test `tests/axis_a_ledger.rs` (274 accepted rows) passed unchanged:

```text
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test axis_a_ledger --test cegis --test holes --test refcheck
```

```text
Running tests/axis_a_ledger.rs ... test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
Running tests/cegis.rs ... test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
Running tests/holes.rs ... test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
Running tests/refcheck.rs ... test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=39283 rc=0 sampled_group_peak_rss_kb=27860 max_process_vmhwm_kb=27860
```

## 4. Test and clippy commands actually run

### Narrow native suites

```text
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test native --test native_semantics --test native_bounded --test checker_layers
```

Verbatim per-target results:

```text
checker_layers: 7 passed; 0 failed
native:         71 passed; 0 failed
native_bounded: 14 passed; 0 failed
native_semantics: 7 passed; 0 failed
cap.sh: group=15453 rc=0 sampled_group_peak_rss_kb=750024 max_process_vmhwm_kb=504500
```

### Library native unit test filter

```text
tools/cap.sh --timeout 600 12G -- cargo test --offline --lib native::
```

```text
running 1 test
test native::bounded::tests::every_outcome_variant_is_named_exactly_once ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1026 filtered out; finished in 0.00s
cap.sh: group=39458 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### Full suite

```text
tools/cap.sh --timeout 2400 12G -- cargo test --offline
```

Result: exit 101. The library test target ran **1026 passed, 1 failed**, and the
single failure is unrelated to this task and pre-existing:

```text
failures:
    tools::config::tests::declared_binary_vars_match_the_source

panicked at src/tools/config.rs:455:9:
assertion `left == right` failed: the TEKMERION_* variables the binary reads and ENV_VARS disagree
  left: {"TEKMERION_ALG_CLOSE", ..., "TEKMERION_CERT_TRACE", ...}
 right: {"TEKMERION_ALG_CLOSE", ..., (no TEKMERION_CERT_TRACE), ...}
test result: FAILED. 1026 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.03s
cap.sh: group=36793 rc=101 sampled_group_peak_rss_kb=193392 max_process_vmhwm_kb=404604
```

`TEKMERION_CERT_TRACE` is read in `src/tools/emit.rs:18416`; neither `src/tools/emit.rs`
nor `src/tools/config.rs` was touched by this task (`git diff --name-only` lists only
`src/native/check.rs`, `src/native/lrat.rs`, `tests/xcii627_refinement.rs`). Because the
lib target failed first, later integration targets in that invocation did not run;
the native/checker/ledger targets listed above were run separately and all passed.

### Clippy

```text
tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
```

Verbatim result:

```text
    Checking tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.00s
cap.sh: group=37985 rc=0 sampled_group_peak_rss_kb=2379928 max_process_vmhwm_kb=1018504
```

## 5. Other Rust ↔ Lean language differences (reported, not changed)

From `research/receipts/xcii627-rust-refinement.md` §4 (A7) and §7 (N2), verified
against the source/Lean definitions:

- **Repeated identical literals:** Rust refuses a repeated literal
  (`LratError::AmbiguousClause`, `detail: "repeated literal"`, `src/native/lrat.rs`)
  while Lean's `Lrat.NonTaut` is only `∀ l ∈ C, negLit l ∉ C` and does not forbid
  repeated identical literals. Rust is **stricter** here, so this does not obstruct
  Rust⇒Lean acceptance; it does block any bidirectional equivalence claim.
- The other items in A1–A11 (byte encoding, certificate/DIMACS canonicality,
  bit-blaster refinement A5, SHA-256 agreement A6, LRAT semantic match A7, runtime
  arithmetic A8, trusted I/O A9, name translation A10, evaluator refinement A11)
  remain the enumerated assumptions / missing proof obligations recorded in XCII.627,
  not new divergences fixed by this task.
- The three language-level divergences named in XCII.627 §6.3 are now closed on the
  Rust side: the Rust checker rejects the forward premise reference, trailing LRAT
  space, and empty deletion `d 0` exactly as the Lean model does.

## 6. Honesty line

The refinement theorem Rust⇒Lean remains **conditional on A1–A11 / G3** unless and
until actually proved; this task does not prove G3 or any Lean theorem. These three
known language divergences (forward premise reference, LRAT trailing whitespace,
empty LRAT deletion) are now **zero** in the Rust checker against the Lean model's
acceptance language, as witnessed by the tests above. No claim is made of
bidirectional equivalence; the repeated-identical-literal difference remains a
known Rust-stricter asymmetry.
