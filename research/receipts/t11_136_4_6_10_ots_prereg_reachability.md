# T11.136.4, T11.136.6, T11.136.10 and doctrine-law baseline repair

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Base HEAD:** `4ef2eb7f17c7b9dfd12ba8fbf96ac7bb475f856a`
- **Worktree:** edits left for orchestrator verification/publication; no commit,
  amend, branch switch or push was made and no subagent was spawned.
- **Measurements:** `research/receipts/t11_136_4_6_10_measurements/`

Acronyms used here: OTS = OpenTimestamps; TODO = the `TODO.md` task queue;
SHA-256 = the cryptographic hash used for all digests.

## 1. T11.136.4 — OTS target mismatches and stamped snapshots

`ots_status --root . --check` reports the existing two target mismatches
(`research/axis-a/sealed-reserve.json.ots` and
`research/sealed/reserve-populations-v4-eligibility.json.ots`). The exact stamped
file versions were recovered byte-identically from git history into read-only
snapshots under `research/sealed/ots-snapshots/`, with full provenance in
`research/sealed/ots-snapshots/manifest.json`:

| anchor | embedded/stamped digest | snapshot | source commit | current target digest |
|---|---|---|---|---|
| `research/axis-a/sealed-reserve.json.ots` | `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61` | `research/sealed/ots-snapshots/sealed-reserve-stamped-04e4555b.json` (3418 B) | `04e4555b93753e11b235977291c438145967c5d4` (T11.102.11) | `8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba` |
| `research/sealed/reserve-populations-v4-eligibility.json.ots` | `5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9` | `research/sealed/ots-snapshots/reserve-populations-v4-eligibility-stamped-9ff36714.json` (38361 B) | `9ff36714fa263a1e18a9f8e13f3ae847037a9db9` (T11.117.2) | `e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed` |

Native check: `ots_status --verify-snapshots` (implemented in
`src/tools/ots_status.rs`) and `tests/t11_136_4_ots_snapshots.rs` prove each
snapshot SHA-256 equals the anchor's embedded digest, the anchor bytes are
unchanged, and each current target is explicitly distinguished as changed and
not matching. The test also tampers a snapshot and manifest fields and confirms
fail-closed refusal; it confirms the committed status still reports exactly
these two anchors as `target_digest_mismatch_paths`.

Raw outputs: `ots_status_check.txt`, `ots_snapshots_verify.json`, and
`key_hashes.txt` in the measurements directory. The verify output shows two
snapshots, two `snapshot_matches_anchor=true`, two
`current_target_matches_anchor=false`, and `explicitly_distinguished=true`.

Preregistration impact (also recorded in
`research/decisions/0041-ots-stamped-snapshots-separate-restamping.md`): neither
mismatched target is a preregistration. `sealed-reserve.json` is the reserve
manifest (the stamped bytes equal the archived `sealed-reserve-v1.json`, which
has its own anchor); `reserve-populations-v4-eligibility.json` is a derived
eligibility report. The reserve3 attempt-2 preregistration (SHA-256
`f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a`) pins the
later eligibility digest `e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed`
and is itself separately OTS-anchored and target-matched. Old `.ots` files were
not rewritten or deleted; decision 0041 requires later changes to be new
separately stamped files, and no target-match claim is made for the changed
current files.

## 2. T11.136.6 — Freeze attempt-2 preregistration history

`src/tools/sealed_prereg.rs` now loads historical source digests from committed
`preregistration-source-digests.json` manifests instead of hashing live
`src/tools/library_trust_guard.rs` and `src/tools/sealed_clean_capture.rs`
(and the other source-pinned files in the sealed-clean image section). Manifests
were added at:

- `research/sealed/reserve3/attempt2/preregistration-source-digests.json`
  (records the anchored attempt-2 preregistration digests: capture driver
  `bce37433...`, trust guard `8bd6e8c9...`, jail `3102d1d4...`, recorded from
  `research/sealed/reserve3/attempt2/preregistration.json` SHA-256
  `f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a`,
  commit `eb5ce394415a`).
- `research/sealed/reserve3/preregistration-source-digests.json` (freezes the
  port-time Python parity digests; see below).
- `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/root/research/sealed/reserve3/attempt2/preregistration-source-digests.json`
  (records the fixture historical payload digests `f9372629...` and
  `8bd6e8c9...`, matching `tool_payloads/*.dat`).

`tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json` was restored
byte-identically from commit `42220b7b9806597fc27875ae0fb2f175167d83eb` to the
original historical Python-recorded document, SHA-256
`cfe29b83cf92f8cc66682e39d978e20d59fce207b39d6e5d11f51395964f3094` (byte-for-byte
matching `python_out.txt`). The test now materialises deliberately tampered
`src/tools/*.rs` copies under the temporary root and proves the generated
document still matches the historical expected bytes/hash; it also removes the
manifest and proves fail-closed refusal instead of falling back to live source
hashing. Raw hashes are in `key_hashes.txt`.

Reserve3 builder check: the expectation had moved from the historical port-time
`740e1a2ee85c9d26fe7884d346ccc2fee1a284e2108a38838edd7e2ede7e4513` to
`059e90707313d435f343cec09470ce33d4783e22a4880b566bf323452040cf9a` when
`src/tools/sealed_clean_capture.rs` changed in commit `890b4364`. It is now
frozen through the same manifest mechanism and the no-write builder emits
`preregistration_sha256 740e1a2ee85c9d26fe7884d346ccc2fee1a284e2108a38838edd7e2ede7e4513`
(`reserve3_prereg_hash.txt`). Honest historical evidence is preserved
separately: the anchored reserve3 preregistration SHA-256
`6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8` (commit
`1f0dd244`) was written when the Python capture driver was `bce37433...` and
jail was `fd9e88eb...`; those values are recorded under
`anchored_preregistration_evidence` in the manifest and the anchored file is
unchanged. The builder's other live research inputs still move its live
parity output by design; only the source digests are frozen, and the anchored
preregistration is never regenerated or rewritten.

## 3. T11.136.10 — Reachability excludes spent ids; rehearse untouched p521

`src/tools/reserve_entrypoint_reachability.rs` now loads excluded targets from
committed metadata: `research/axis-a/sealed-reserve-spent.json` and
`research/axis-a/disclosed-development-allowlist.json` (no hardcoded target
id). Rows report `spent_target`, `development_exposed_target` and
`excluded_by_reserve_metadata`; excluded targets are not eligible and are
recorded with the exact metadata reason. Counts add
`excluded_spent_targets` and `excluded_development_exposed_targets`.

A private same-shape rehearsal record for untouched
`arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` was generated with the
existing plan-only rehearsal mechanism on the committed private witness
`arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT` and private files
`research/dev-corpus/tomont-real/bignum_tomont_real_p521.o` (object SHA-256
`cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10`) and
`research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt` (query
SHA-256 `5cb09d46681aee6592392b1631c82e844fc93fd165297bf33ac9b272942fe524`).
The record is appended to `research/receipts/t11_118_18-entrypoint-rehearsal.json`
with `protected_target_probed=false`, `reserve_spend_applied=false`,
`answer_written=false`, `workdir_entries=[]`, returncode 0 and observed route
`forward-mont`. No protected target was probed and no reserve spend occurred.

Actual audit output (`reachability_audit.json`): `targets_total=33`,
`targets_v4_supported=5`, `private_witness_only=5`, `eligible=1`,
`excluded_spent_targets=1`, `excluded_development_exposed_targets=0`.
`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` is excluded with reason
`excluded from reserve eligibility: target is recorded spent in research/axis-a/sealed-reserve-spent.json`;
`arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` is the sole eligible target
and carries the p521 rehearsal; without the rehearsal the p521 row is not
eligible. Tests in `tests/t11_118_18_entrypoint_reachability.rs` cover both
outcomes, tampered rehearsal refusal, and exposed-only witness refusal.

## 4. T11.128.2 doctrine-laws baseline repair

`doctrine-laws --check` previously refused 17 post-adoption TODO identifiers
(`T11.127.15`, `T11.127.16`, `T11.136.1`–`T11.136.15`). They are now declared
in `research/doctrine-laws-checklist.json` (one objective and `tbc_impact=unchanged`
each, with rationales), and the adoption baseline was refreshed by the native
command:

```text
$ ./target/debug/t11_128 doctrine-laws --root . --write-baseline research/doctrine-laws-todo-baseline.json
doctrine_laws: wrote baseline research/doctrine-laws-todo-baseline.json (item_count=110)
$ ./target/debug/t11_128 doctrine-laws --root . --check
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=21 todo_items=110 grandfathered=110 new_declared=0 problems=0
```

`tests/t11_128_doctrine_laws.rs` expectations were updated to 110 items, 21
checklist entries and zero new undeclared items; the future-item fail-closed
tests (`new_todo_item_requires_declaration_and_accepts_valid_ones`,
`declarations_refuse_multiple_unknown_and_malformed_objectives`) still pass,
so a genuinely new undeclared item continues to fail closed.

## 5. Build and test measurements

`free -g` before build (`free_g.txt`): total 125 GiB, used 24, free 95,
available 100 GiB (>= 3 x 8 GiB cap). Build and tests ran under
`tools/cap.sh 8G` with
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`, `CARGO_INCREMENTAL=0`, `-j1 --offline`.

Build (`build_bins.txt`): `rc=0`, `Finished dev profile`.

Touched suites (`tests_touched.txt`): all passed, 0 failed:
`t11_118_18_entrypoint_reachability` 4, `t11_128_doctrine_laws` 4,
`t11_131_6a_corpus_sealed_tools` 20, `t11_136_4_ots_snapshots` 2,
`t11_136_7_fixture_refresh` 4.

Sealed/prereg/OTS suites (`tests_sealed_ots.txt`): all passed, 0 failed:
`t11_131_3_measurement_tools` 13, `t11_131_8a_python_test_batch` 104,
`t11_131_8b_python_test_batch` 85, `t11_131_8g_python_test_batch` 132.

Derived reports regenerated after the `TODO.md` provenance change:
`research/todo-index.{json,md}` (`todo_index`), `research/DASHBOARD.md`,
`research/dashboard.json` (`research_dashboard`),
`research/axis-a/lifecycle-perf-receipt.{json,md}` (`lifecycle_perf_receipt`),
`research/axis-a/performance-ambitions.{json,md}`
(`performance_ambitions_report`). Seven affected T11.131.3 fixtures were
refreshed through `./target/debug/fixture_refresh --root . --apply` with
written reasons recorded in `research/fixture-refresh-manifest.json` (the
manifest now has 12 reasoned entries; the T11.136.7 test expectation was
updated accordingly). The attempt-2 expected fixture restoration is also
recorded there with its written reason and historical source snapshot.
`fixture_refresh --check` reports `OK entries=12`.

## 6. Required checks and scope limitations

Exact outputs of the required checks and raw artifact hashes are in
`research/receipts/t11_136_4_6_10_measurements/`; `schema_conformance --json`
reports `ok=true schema_count=109 breaking_changes=0 additive_changes=0
errors=[]`; `oracle_parity --verify-freeze` reports
`ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json ... oracles=29 bytes=1687612`;
`receipt_lint`, `todo_lint`, `todo_index --check`, `research_dashboard --check`,
`port_inventory --check`, `port_acceptance --check` and `port_parity --check`
were run after the final derived-report/fixture updates. `git status --porcelain
-- '*.py'` is empty and `wc -l research/axis-a/proof-consultations.jsonl` is 0.

Honest limitations:

- The two historical `.ots` anchors still report `target_match=NO`; that is the
  honest state. Their stamped versions are now preserved as snapshots and the
  current changed files are explicitly distinguished; no `target_match=yes`
  claim is made and no `.ots` file was altered.
- The attempt-2 fixture is the synthetic reduced fixture whose original
  Python-recorded hash is `cfe29b83...`; it is not the full anchored attempt-2
  preregistration `f9855d0b...`, which is preserved unchanged. The reserve3
  builder freezes source digests only and its other live inputs remain live
  inputs by design; the anchored reserve3 preregistration `6f68fa63...` is
  preserved and anchored separately.
- `arm.bignum_tomont_p521` is eligible only through the committed private-witness
  rehearsal; no protected target was probed and no reserve spend was applied.
  The other v4-supported targets remain ineligible without their own rehearsal
  records.
- No full-suite run was performed here (T11.136.15 covers the full-suite
  confirmation); only the touched and relevant sealed/prereg/OTS suites were
  run. No `.py` file, protected path, OCaml work-in-progress or new dependency
  was modified.

## 7. Verbatim required-command outputs

```text
$ ./target/debug/receipt_lint .
receipt_lint: 1 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected TODO.md
receipt_lint: 0 offender(s), 1 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion

$ ./target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ ./target/debug/todo_lint --root .
todo_lint: OK TODO.md=99344 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ ./target/debug/todo_index --root . --check
todo_index: OK

$ ./target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ ./target/debug/schema_conformance --root . --json
ok=true schema_count=109 breaking_changes=0 additive_changes=0 errors=[]
(full JSON in schema_conformance.json)

$ ./target/debug/oracle_parity --verify-freeze --root .
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
(29 per-entry lines in oracle_parity_verify_freeze.txt)

$ ./target/debug/port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621516 markdown_bytes=51581

$ ./target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162525 markdown_bytes=56278

$ ./target/debug/port_parity --root . --check
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025932 markdown_bytes=70569

$ git status --porcelain -- '*.py'
(empty)

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl

$ ./target/debug/t11_128 doctrine-laws --root . --check
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=21 todo_items=110 grandfathered=110 new_declared=0 problems=0

$ ./target/debug/ots_status --root . --check
SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14
TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots
ots_status: OK anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14

$ ./target/debug/sealed_reserve3_build_preregistration
preregistration_sha256 740e1a2ee85c9d26fe7884d346ccc2fee1a284e2108a38838edd7e2ede7e4513
```
