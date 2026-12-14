# XCII.603 — make the protected, development-excluded evaluation reserve mandatory in the evaluation modes

Date: 2026-12-14
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging`; HEAD at the run: `626fd9b`.

**Result in one line:** the reserve manifest is now refused when absent in
`sealed-eval` and `spent` (fail closed), absence stays permitted (and is now
documented as deliberate) in `develop`, and the "blind" description has been
replaced everywhere it described the reserve with "protected, development-excluded
evaluation reserve".

## 1. The defect

### 1a. Absence was silently treated as an empty reserve

At HEAD `626fd9b`, `src/tools/guard.rs:1804` (`fn load_reserve`, `fn` at line
1808) returned `Ok(None)` when the tracked manifest was absent:

```rust
fn load_reserve(&self) -> Result<Option<SealedReserve>> {
    let path = default_reserve_path(&self.repo);
    if !path.exists() {
        return Ok(None);
    }
    load_sealed_reserve(&path).map(Some)
}
```

`reserve_check` (`src/tools/guard.rs:1820`) called it in every mode and only
refused when the returned value was `Some` and contained the id:

```rust
if let Some(reserve) = self.load_reserve()? {
    if reserve.tasks.contains(task) {
        return Err(Refused::new(format!(
            "reserve task {task:?} is sealed in {RESERVE_MANIFEST_PATH}; refused in {} mode",
            self.mode.name()
        )));
    }
}
```

A *present* but altered manifest was already refused by `load_sealed_reserve`
(the `sha256` digest is checked against `reserve_tasks_digest`). The hole was
absence: deleting `research/axis-a/sealed-reserve.json` made every reserved id
admissible again in `sealed-eval` and `spent` (`enum Mode`,
`src/tools/guard.rs:1649`).

### 1b. The description overstated the artifact

The reserve is enumerated in a tracked, public file, so calling it "blind"
claimed more than the artifact supports. The accurate description is
"protected, development-excluded evaluation reserve".

## 2. The fix

`src/tools/guard.rs`:

- `load_reserve` still returns `Ok(None)` for absence, so "is the file there"
  and "is absence allowed" stay separate questions. Its doc comment now says the
  caller decides.
- `reserve_check` now matches the `None` case explicitly. When the manifest is
  absent and `self.admitted()` is true (`Mode::SealedEval` or `Mode::Spent`) it
  refuses with a message naming `RESERVE_MANIFEST_PATH` and the mode. In
  `Mode::Develop` it returns `Ok(())`, and the doc comment records that this
  asymmetry is deliberate because development tooling must work on a tree
  without repo state.

The refusal message is:

```text
reserve manifest research/axis-a/sealed-reserve.json is absent and is mandatory in <mode> mode; refusing (fail closed)
```

Wording changes (no semantic change, same path and keys):

- `RESERVE_MANIFEST_PATH` doc comment, the `SealedReserve` struct doc comment,
  `load_sealed_reserve` doc comment, the `load_reserve` and `reserve_check` doc
  comments, the test-section banner, and the `research/axis-a/sealed-reserve.json`
  `note` field now say "protected, development-excluded evaluation reserve"
  (or "protected evaluation reserve"). `tasks`, `sha256`, `size`, `seed`,
  `seed_sha256`, `schema`, `algorithm` and `filter` are unchanged in that file.
- `research/receipts/xcii599-reserve.md`: the title, §3 heading, the "blind
  pool" sentence in §2 and the closing "blind-pool" sentence in §8 were
  reworded. Recorded measurements, hashes and fenced command output were not
  altered.

## 3. New tests

Four tests were added to `mod tests` in `src/tools/guard.rs`, using a
repository-shaped temp tree with no reserve manifest and the existing
`GuardPolicy::new` constructor:

| test | what it proves |
| --- | --- |
| `sealed_eval_without_a_reserve_manifest_is_refused` | `sealed-eval` with no manifest refuses; the message names the manifest path and the mode |
| `spent_without_a_reserve_manifest_is_refused` | `spent` with no manifest refuses; the message names the manifest path |
| `develop_without_a_reserve_manifest_is_allowed` | `develop` with no manifest still allows a non-reserved id |
| `a_reserve_id_is_refused_in_sealed_eval_mode` | a `sealed-eval` policy on the real repo still refuses a reserved id |

## 4. Command output (verbatim)

Before the capped run, `free -g` reported (available 83 GB, at least 3× the
12 GB cap):

```text
              total        used        free      shared  buff/cache   available
Mem:             125          42          20           0          63          83
Swap:            125           1         124
```

### 4a. Focused filter, as specified

```text
$ cargo test --offline guard 2>&1 | tail -40
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

     Running tests/xcii364_mont_discovery.rs (target/debug/deps/xcii364_mont_discovery-8d9246a473238199)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.00s

     Running tests/xcii364_x86_madd_zero_trip.rs (target/debug/deps/xcii364_x86_madd_zero_trip-a83b53c9399676dd)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/xcii424_inner_addend.rs (target/debug/deps/xcii424_inner_addend-72571ab8786c14d1)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/xcii582_dev_object_root.rs (target/debug/deps/xcii582_dev_object_root-3947ba62542e556c)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/xcii596_windows_entry.rs (target/debug/deps/xcii596_windows_entry-9468c4c7d85ceaec)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/xcii99_windows_region.rs (target/debug/deps/xcii99_windows_region-b1373c275770f323)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
```

Because the filter's `tail -40` shows only integration targets, the library
unit tests were also run directly (verbatim):

```text
$ cargo test --offline --lib guard::tests 2>&1 | tail -30
test tools::guard::tests::a_manifest_tag_that_disagrees_with_the_attestation_is_refused ... ok
test tools::guard::tests::a_mismatched_emitter_digest_is_refused ... ok
test tools::guard::tests::a_mismatched_manifest_digest_is_refused ... ok
test tools::guard::tests::a_malformed_reserve_file_is_refused ... ok
test tools::guard::tests::an_attestation_with_unknown_keys_is_refused ... ok
test tools::guard::tests::an_emitter_arch_absent_from_the_attestation_is_refused ... ok
test tools::guard::tests::an_attestation_round_trips_through_the_parser ... ok
test tools::guard::tests::malformed_ids_are_refused ... ok
test tools::guard::tests::a_non_reserve_id_is_not_refused ... ok
test tools::guard::tests::develop_without_a_reserve_manifest_is_allowed ... ok
test tools::guard::tests::the_old_grammar_remains_a_subset ... ok
test tools::guard::tests::sealed_eval_without_a_reserve_manifest_is_refused ... ok
test tools::guard::tests::spent_without_a_reserve_manifest_is_refused ... ok
test tools::guard::tests::a_reserve_id_is_refused_in_develop_mode ... ok
test tools::guard::tests::a_reserve_id_is_refused_in_sealed_eval_mode ... ok
test tools::guard::tests::the_population_ids_parse_under_the_extended_grammar ... ok
test tools::guard::tests::a_valid_shape_is_still_not_authority ... ok
test tools::guard::tests::develop_mode_still_refuses_held_out_markers ... ok
test tools::guard::tests::a_reserved_id_cannot_be_smuggled_through_spent ... ok
test tools::guard::tests::a_listed_proof_path_is_never_readable ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 977 filtered out; finished in 0.00s
```

### 4b. Full suite, as specified

```text
$ tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.14s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=230920 rc=101 sampled_group_peak_rss_kb=1060928 max_process_vmhwm_kb=402724
```

### 4c. The failure is pre-existing

The task's acceptance asks for a green full suite. It is not green on this
tree, and the failing test is not caused by this change. The three modified
files were stashed so the tree was pristine at HEAD `626fd9b`, and the single
test was rerun (verbatim):

```text
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle regenerated_dimensions_reproduce_the_hand_guided_row 2>&1 | tail -60
test regenerated_dimensions_reproduce_the_hand_guided_row ... FAILED

---- regenerated_dimensions_reproduce_the_hand_guided_row stdout ----

thread 'regenerated_dimensions_reproduce_the_hand_guided_row' (236660) panicked at tests/evidence_lifecycle.rs:194:5:
the reproducibility census must move with the 272-row population and the refreshed emitter source; output:
wrote /tmp/tekmerion-evidence-lifecycle-236659-tree/regenerated.csv
wrote /tmp/tekmerion-evidence-lifecycle-236659-tree/keys.csv
rows 272
observation_denominator 239 admitted, 33 refused, of 272 (benchmark 239/272, extra 0/0)
current_emission_rows 272
policy_differences 227 rows 1 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=272 no=0 unknown=0
valid_proof: yes=272 no=0 unknown=0
currently_reproducible: yes=0 no=46 unknown=226
dependency_closed: yes=272 no=0 unknown=0
artifact_bound: yes=272 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.30s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=233319 rc=101 sampled_group_peak_rss_kb=5267204 max_process_vmhwm_kb=5425652
```

The same census/source-identity mismatch (`currently_reproducible: yes=0 no=46
unknown=226`) and the same recorded-vs-actual digest mismatches appear with and
without this change, so this task did not introduce them. Fixing them would
require refreshing `research/axis-a/current-emission.csv` and the recorded
freeze digests, which are outside this task's allowed file set.

### 4d. Clippy

```text
$ cargo clippy --offline --all-targets -- -D warnings 2>&1 | tail -20
    Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.83s
```

### 4e. Receipt-lint check

```text
$ python3 tools/receipt_lint.py 2>&1 | tail -9
REFUSED receipts/xcii572-x86-p384.md
REFUSED receipts/xcii576-p384-witness.md
REFUSED receipts/xcii582-dev-recurrence.md
REFUSED receipts/xcii583-benchmark-folds.md
REFUSED receipts/xcii589-montmul-core.md
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The five offenders are pre-existing and none is this receipt: the lint reports
no finding for `research/receipts/xcii603-reserve-mandatory.md`.

## 5. Files changed

```text
$ git --no-pager diff --name-status 626fd9b
M	research/axis-a/sealed-reserve.json
M	research/receipts/xcii599-reserve.md
A	research/receipts/xcii603-reserve-mandatory.md
M	src/tools/guard.rs

$ git --no-pager diff --stat 626fd9b
 research/axis-a/sealed-reserve.json            |   2 +-
 research/receipts/xcii599-reserve.md           |  13 +-
 research/receipts/xcii603-reserve-mandatory.md | 309 +++++++++++++++++++++++++++++++++++++++++++++
 src/tools/guard.rs                             | 162 ++++++++++++++++++++++--
 4 files changed, 466 insertions(+), 20 deletions(-)
```

Only the four allowed paths are touched: `src/tools/guard.rs`,
`research/axis-a/sealed-reserve.json` (the `note` field only),
`research/receipts/xcii599-reserve.md`, and this receipt.
