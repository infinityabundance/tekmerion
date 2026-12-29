# T11.136.6 — attempt-2 preregistration `.bench`/local-binary pinned-input audit

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
`ebd3a22360f5d8694f31e3bae83ffee69bd02ecb`. No git write was performed; the
work is left in the working tree for orchestrator verification and publication.
No `.py` file was created, edited, renamed or deleted. The anchored
`research/sealed/reserve3/attempt2/preregistration.json` and its `.ots` were
not modified, and no protected proof path or answer text was opened.

## Complete live-input list from the builder source

`src/tools/sealed_prereg.rs::attempt2_build_preregistration_doc` reads:

- Source inputs from the committed historical manifest
  `research/sealed/reserve3/attempt2/preregistration-source-digests.json`
  (and the fixture copy), never by hashing live source files:
  `cold_loader_source` (`tools/sealed_clean_cold_main.ml`),
  `capture_driver` (`tools/sealed_clean_capture.py`),
  `verdict_producer` (`tools/w1_hol_capture.ml`),
  `library_trust_guard` (`tools/library_trust_guard.py`),
  `jail_wrapper` (`tools/sealed_jail.sh`).
- Live local/git-ignored inputs hashed from the working root:
  - `.bench/problems.json` → `digests.problems_sha256`;
  - `target/release/emit` → checked against
    `research/sealed/frozen.json::engine_binaries.emit.sha256` before the
    document is built, and recorded in
    `frozen_engine.engine_binaries.emit.sha256`;
  - `target/release/emit_x86` → checked against
    `research/sealed/frozen.json::engine_binaries.emit_x86.sha256`, recorded
    in `frozen_engine.engine_binaries.emit_x86.sha256`;
  - `target/release/guard` → `frozen_engine.guard_binary.sha256`;
  - `target/release/adjudicate` → `frozen_engine.adjudicator_binary.sha256`.
- Committed fixture metadata inputs (25 files) listed individually in the new
  pinned-input manifest under `hashed_committed_inputs`, including
  `research/sealed/reserve3/attempt2/{targets,guard-manifest,harness-manifest,harness-manifest-jail,freeze-attestation}.json`,
  the attempt-2 query file, the attempt-1 evidence files, the v4 population
  artifacts, the reserve/spent files, the sealed-clean image inputs and the
  historical source-digest manifest itself.

## Committed pinned-input manifest

Added `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/pinned-inputs.json`
(schema `tekmerion.attempt2-prereg-pinned-inputs/v1`, SHA-256
`1b2dbe6c262d6660a5a438f04a51f63f6cb7fcebe3656fc30d890110841d0c8c`). It
records, with provenance, every fixture root file (33 files): the five canned
local inputs, the 25 committed fixture inputs, and the five historical
source-digest inputs. Canned fixture local inputs:

| input | fixture sha256 | anchored document sha256 |
|---|---|---|
| `.bench/problems.json` | `477742ede79a6c40ad4b4395c3b541626a43c67bc3e87fe41e31f8ec626fff82` | `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4` |
| `target/release/emit` | `46124f277eed0fe0386b4e05177d78f6d8f2237225ae0af8b902c10da534ff62` | `3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9` |
| `target/release/emit_x86` | `caf3d10a5c6686d4ad4c1b3298644f536e153da95ac6de155639ee7b8e35787c` | `ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1` |
| `target/release/guard` | `f3773345628fa91d8a580fa916287d6226d99fce6475d378d15e81c4589a17cc` | `2e92bbfcb1c15af43b8acbd1124eb98bbb3880d6936594eadebf181e81739484` |
| `target/release/adjudicate` | `b7ee7a15894afb3f68d40d5b4f581caa6289d0858d6a6f79ae69626430f03e23` | `ffe7906cc194338caedba0d8280d4311296a374f1a8911ca8cca9236593ec77f` |

Provenance fields record the fixture root, Python-prototype commit
`42220b7b9806597fc27875ae0fb2f175167d83eb`, historical expected document
SHA-256 `cfe29b83cf92f8cc66682e39d978e20d59fce207b39d6e5d11f51395964f3094`,
anchored preregistration SHA-256
`f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a`, and
anchored `.ots` SHA-256
`de115b0798c89725f99f99234e41fa0ee0c1731a6fa08d8c8abd69f1cf2fbfc8`
(`key_digests.txt`). The historical `expected.json` bytes and both anchored
files were unchanged.

### `.bench` distinction

The builder hashes exactly one `.bench` path: `.bench/problems.json`, recorded
in `hashed_live_inputs` and emitted as `digests.problems_sha256`. The generated
document also contains 13 `.bench` string occurrences in documentation/command
fields (`exact_commands.preflight`, `exact_commands.emission`,
`exact_commands.cold_capture`, `sealed_clean_image.image_dir`, and
`targets[0].object`); they are listed under `unhashed_bench_references` with
`hashed=false` and are never opened or hashed by the builder. The manifest
records the total expected occurrence count (13), and the test checks each
reference location and fragment against `expected.json`.

## Tests added and outputs

Two tests were added to `tests/t11_131_6a_corpus_sealed_tools.rs`:

- `attempt2_pinned_inputs_manifest_matches_fixture_and_historical_document` —
  verifies the pinned manifest against all 33 fixture files, cross-checks every
  recorded document field against `expected.json` and the anchored
  preregistration, checks the historical/anchored hashes, validates the `.bench`
  audit and re-runs the builder on a temp fixture copy to confirm byte-for-byte
  historical expected output.
- `attempt2_pinned_input_tamper_detected_and_source_edits_do_not_move_expected`
  — tampers each of the five local inputs and one committed input in turn:
  manifest validation detects pinned-input drift; tampering `emit` or
  `emit_x86` makes the builder refuse (`disagrees with frozen.json`); tampering
  `.bench/problems.json`, `guard`, `adjudicate`, or a hashed committed input
  changes the generated document and exposes the new digest; tampering the
  fixture root `tools/*` sources and adding live `src/tools/*.rs` files still
  produces the historical expected document byte-for-byte.

```text
$ cargo test --offline --test t11_131_6a_corpus_sealed_tools attempt2
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.05s
```

```text
$ cargo test --offline --test t11_131_6a_corpus_sealed_tools
running 22 tests
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.81s
```

Raw logs: `cargo_test_t11_131_6a_attempt2.txt` and
`tests_affected_t11_136.txt`.

## Honest limitations

- The attempt-2 fixture is the synthetic reduced fixture whose recorded
  expected hash is `cfe29b83…`; it is not the full anchored attempt-2
  preregistration `f9855d0b…`, which remains preserved and anchored separately.
- The fixture's local binary inputs are small canned standing files; the
  anchored preregistration records the real binary digests in the same fields
  (`anchored_sha256` in the pinned manifest). No release binary was rebuilt or
  replaced by this task.
- The pinned manifest is an audit artifact; the builder itself was not changed
  and continues to record live input digests into the generated document. The
  test detects drift between the committed fixture and its pins, and proves
  the historical document is immutable under later source edits.
