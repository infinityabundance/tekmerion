# XCII.654 — sealed engine refreeze and automatic harness session/wall-time accounting

Task **P0** on repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
dispatch HEAD `4352e24450d246f9a6080f94fa3ce4feb519a930` (`T11.106.3 done`);
working tree clean at dispatch. **No commit, push, tag, branch switch or branch
creation was made.** No network was used. No new sealed run or coverage claim
is made. Historical receipts XCII.632/637/638 were not modified; their missing
session/time accounting is handled separately in
`research/receipts/xcii654b-session-budget-erratum.md`.

## 0. Resource record

Initial check (before the release build):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          72           0          22          94
Swap:            125          71          53
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.3T   27G  98% /mnt/1tb_kingston
```

Available memory was 94 GiB, above `3 × 12G = 36 GiB`; disk had 27 GB free,
above the 3 GB floor. Final check after all runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          31          71           0          23          94
Swap:            125          71          53
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.3T   27G  98% /mnt/1tb_kingston
```

Every cargo/test/clippy/emit/kernel command ran through `tools/cap.sh`, one
heavy command at a time.

## 1. Part A — refreeze the sealed engine

### 1.1 Release build (offline, capped)

```text
$ tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
   Compiling tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 10s
cap.sh: group=91550 rc=0 sampled_group_peak_rss_kb=3309524 max_process_vmhwm_kb=2194164
```

(The build ran before the Part B `cap.sh` edit, so its summary line predates the
new `elapsed_s` suffix.) The release binaries exist:

```text
$ ls -l target/release/emit target/release/emit_x86
-rwxr-xr-x 2 one one 5986712 Dec 15 18:51 target/release/emit
-rwxr-xr-x 2 one one 6078632 Dec 15 18:51 target/release/emit_x86
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef  target/release/emit
be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea  target/release/emit_x86
3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d  Cargo.lock
```

### 1.2 Freeze regeneration and determinism

```text
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-first.json
freeze_sealed_engine: wrote /tmp/frozen-first.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-second.json
freeze_sealed_engine: wrote /tmp/frozen-second.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp /tmp/frozen-first.json /tmp/frozen-second.json && echo determinism=byte-identical
determinism=byte-identical
$ python3 tools/freeze_sealed_engine.py
freeze_sealed_engine: wrote /mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp /tmp/frozen-first.json research/sealed/frozen.json && echo committed=matches-regenerated
committed=matches-regenerated
```

The manifest binding did not change (`manifest_sha256
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`, prefix
`4437f90f`), the dependency count remains 11, the engine profile is `release`,
the OCaml stamp version is `5.4.0`, and egress remains `unverified`.

Freeze before → after (HEAD vs regenerated `research/sealed/frozen.json`):

| field | before | after |
|---|---|---|
| `Cargo.lock` sha256 | `ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3` | `3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d` |
| `tekmerion` version | `0.5.1` | `0.5.3` |
| `emit` bytes / sha256 | `5833720` / `9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219` | `5986712` / `f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef` |
| `emit_x86` bytes / sha256 | `5874360` / `75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb` | `6078632` / `be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea` |

### 1.3 Artifact store refresh and 8 MiB check

```text
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef uncompressed=5986712 stored=1726228 path=research/sealed/artifacts/sha256/f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef.xz
store: emit_x86 digest=be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea uncompressed=6078632 stored=1739376 path=research/sealed/artifacts/sha256/be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea.xz
store=ok stored=2 total_store_bytes=6515700 budget_bytes=20971520
$ find research/sealed/artifacts -type f -printf '%s %p\n' | sort -rn
1739376 research/sealed/artifacts/sha256/be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea.xz
1726228 research/sealed/artifacts/sha256/f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef.xz
1542492 research/sealed/artifacts/sha256/b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8.xz
1507604 research/sealed/artifacts/sha256/1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6.xz
1737 research/sealed/artifacts/README.md
```

The two new tool-generated blobs are 1,726,228 B and 1,739,376 B, both below
the 8,388,608 B (8 MiB) AGENTS §7b limit. The two older store blobs were left
untouched; none exceeds 8 MiB. Nothing was committed in this task (the
orchestrator handles git), so no oversized blob was committed.

Store verification and self-test:

```text
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef bytes=5986712 stored=1726228 path=research/sealed/artifacts/sha256/f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef.xz
verify: emit_x86 ok digest=be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea bytes=6078632 stored=1739376 path=research/sealed/artifacts/sha256/be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea.xz
verify=ok artifacts=2 store=research/sealed/artifacts
$ python3 tools/frozen_artifact.py --self-test
frozen_artifact self-test ok valid store verifies
frozen_artifact self-test ok missing artifact fails
frozen_artifact self-test ok mismatched artifact fails
frozen_artifact self-test ok restore reproduces the digest
frozen_artifact self-test ok (0 failure(s))
```

### 1.4 Freeze tests

`tests/xcii228_sealed_freeze.rs` had both stale expected-red attributes removed:
`the_freeze_is_deterministic` and `the_frozen_artifacts_are_preserved_by_content_id`
(their comments referenced the 0.5.1 engine / old store state). Run:

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
Compiling tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.45s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-bd0622d3ac1c0668)

running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s

cap.sh: group=95458 rc=0 sampled_group_peak_rss_kb=120376 max_process_vmhwm_kb=116592 elapsed_s=0.741
```

### 1.5 Freeze authenticity / evidence dimensions

```text
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
```

Historical cell bounds (unchanged, not hand-edited):

```text
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 274
dimensions_checked 2466
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

The generated dashboard currently reports `engine_freeze_match`
`yes 19 / no 222 / unknown 33` (from the committed
`research/axis-a/evidence-dimensions.csv`, rendered in `research/DASHBOARD.md`
line 42 and `research/dashboard.json`). No sanctioned mode refreshes
`engine_freeze_match` in place: `tools/evidence_dimensions.py
--refresh-emission` touches only `currently_reproducible` and
`currently_reproducible_reason`. New observations captured/admitted under the
refrozen engine will compute `engine_freeze_match=yes`; historical rows remain
`no` where they were recorded against the earlier freeze, by design. Follow-up
(if a historical cell refresh is wanted) is a policy-directed re-adjudication
or a dedicated evidence audit, not a hand edit of the CSV.

## 2. Part B — automatic kernel-session count and wall time

### 2.1 `tools/cap.sh`

Minimal backward-compatible extension:

* wall time is measured from wrapper start to child completion
  (`date +%s%N`) and appended to the existing stderr summary as
  ` elapsed_s=<seconds to 3dp>`;
* the existing prefix `cap.sh: group=… rc=… sampled_group_peak_rss_kb=… max_process_vmhwm_kb=…`
  is unchanged, so `tools/re_adjudicate.py`'s `PEAK_RE` still matches;
* when `TEKMERION_CAP_LEDGER=<file>` is set, one deterministic JSONL record is
  appended per invocation (parent directory created) with `elapsed_s`,
  `epoch_s`, `group`, `max_process_vmhwm_kb`, `rc`, and
  `sampled_group_peak_rss_kb`; no command text, environment or secrets are
  recorded;
* the header documentation records the new field, ledger format and
  backward-compatible prefix.

Backward-compatibility check against the real parser regex:

```text
PEAK_RE_match= True groups= ('0', '0')
```

`tools/sealed_capture.sh` was not modified. All of its compile, link, kernel
and retry invocations call `tools/cap.sh`, so exporting `TEKMERION_CAP_LEDGER`
to the capture records each capped invocation, including the link step whose
cap summary stderr was historically redirected to `/dev/null`. The kernel
attempt count itself remains sourced from `sealed_capture.sh`'s
`===EXEC CTOR=== ctor=... retried=...` and `sealed:` verdict lines;
`kernel_sessions` in the ledger summary counts capped harness sessions (which
include compile/link/run/retry), as documented in `tools/session_budget.py`.

### 2.2 `tools/session_budget.py` and tests

New stdlib-only helper:

* reads a cap ledger (JSONL produced by `cap.sh`, plus TSV or `key=value`
  records for other producers);
* prints `kernel_sessions=<n> elapsed_s=<sum 3dp> max_session_s=<n> nonzero_rc=<n>`;
* `--receipt FILE` idempotently appends or replaces only the block between
  `<!-- TEKMERION_HARNESS_SESSIONS -->` and `<!-- END TEKMERION_HARNESS_SESSIONS -->`,
  preserving all other receipt prose; duplicate/malformed markers are refused;
* `--check` makes no edits and fails when the receipt block is absent or does
  not match the current ledger summary.

Unit tests (`tools/test_session_budget.py`, stdlib `unittest`):

```text
$ python3 tools/test_session_budget.py -v
test_empty_ledger (__main__.ParseTests.test_empty_ledger) ... ok
test_jsonl_records (__main__.ParseTests.test_jsonl_records) ... ok
test_key_value_records (__main__.ParseTests.test_key_value_records) ... ok
test_malformed_json_rejected (__main__.ParseTests.test_malformed_json_rejected) ... ok
test_missing_elapsed_rejected (__main__.ParseTests.test_missing_elapsed_rejected) ... ok
test_negative_elapsed_rejected (__main__.ParseTests.test_negative_elapsed_rejected) ... ok
test_rounding_to_three_places (__main__.ParseTests.test_rounding_to_three_places) ... ok
test_tsv_with_header (__main__.ParseTests.test_tsv_with_header) ... ok
test_append_preserves_prose_and_is_idempotent (__main__.ReceiptTests.test_append_preserves_prose_and_is_idempotent) ... ok
test_cli_update_and_check (__main__.ReceiptTests.test_cli_update_and_check) ... ok
test_duplicate_markers_refused (__main__.ReceiptTests.test_duplicate_markers_refused) ... ok
test_missing_end_marker_refused (__main__.ReceiptTests.test_missing_end_marker_refused) ... ok
test_update_and_check_round_trip (__main__.ReceiptTests.test_update_and_check_round_trip) ... ok
test_update_only_between_markers (__main__.ReceiptTests.test_update_only_between_markers) ... ok

----------------------------------------------------------------------
Ran 14 tests in 0.001s

OK
```

`python3 tools/session_budget.py --help` exits 0 and prints the ledger format,
summary line, marker block and `--check` semantics.

### 2.3 Real tiny-run demonstration (temp files under `/tmp`)

```text
$ TEKMERION_CAP_LEDGER=/tmp/xcii654-demo-ledger.jsonl tools/cap.sh --timeout 30 512M -- python3 -c 'print("harmless demo")'
harmless demo
cap.sh: group=95147 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.024
$ cat /tmp/xcii654-demo-ledger.jsonl
{"elapsed_s":0.024,"epoch_s":1797360786,"group":95147,"max_process_vmhwm_kb":0,"rc":0,"sampled_group_peak_rss_kb":0}
$ python3 tools/session_budget.py --ledger /tmp/xcii654-demo-ledger.jsonl --receipt /tmp/demo-receipt.md
kernel_sessions=1 elapsed_s=0.024 max_session_s=0.024 nonzero_rc=0
session_budget: receipt=updated path=/tmp/demo-receipt.md
$ cat /tmp/demo-receipt.md
# Demo receipt

Existing prose.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=1 elapsed_s=0.024 max_session_s=0.024 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
$ python3 tools/session_budget.py --ledger /tmp/xcii654-demo-ledger.jsonl --receipt /tmp/demo-receipt.md --check
kernel_sessions=1 elapsed_s=0.024 max_session_s=0.024 nonzero_rc=0
session_budget: check=ok path=/tmp/demo-receipt.md
```

### 2.4 Cap group-kill control (outer call capped)

```text
$ tools/cap.sh --timeout 120 4G -- bash tests/cap_group_kill.sh
Out of memory during evaluation.
Terminated                 sleep 300
cap.sh: TIMEOUT after 3s; process group 95197 signalled (TERM then KILL)
cap.sh: group=95197 rc=124 sampled_group_peak_rss_kb=16700 max_process_vmhwm_kb=11476 elapsed_s=4.026
CONTROL cap_rc=124
CONTROL parent_pid=95197 child_pid=95199
CONTROL recorded:
CONTROL   CHILD_STATUS=2
CONTROL   PARENT_SLEEPING=95197
CONTROL   PARENT_TERM=143
CONTROL alive_after=0
CONTROL ps_after:
    PID    PGID STAT COMMAND
CONTROL PASS
cap.sh: group=95176 rc=0 sampled_group_peak_rss_kb=39312 max_process_vmhwm_kb=6608 elapsed_s=4.039
```

### 2.5 Clippy (Rust test file changed only by removing ignore attributes/comments)

```text
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.06s
cap.sh: group=95772 rc=0 sampled_group_peak_rss_kb=202620 max_process_vmhwm_kb=74408 elapsed_s=0.103
```

### 2.6 Historical session/time erratum

See `research/receipts/xcii654b-session-budget-erratum.md` for the recovered
per-round counts and the explicit statement that historical per-session elapsed
time and totals are **not recoverable from stored logs**. Future receipts must
include the automatic `kernel_sessions=... elapsed_s=...` footer written by
`tools/session_budget.py`.

## 3. Dashboard check (generated docs not edited)

```text
$ python3 tools/research_dashboard.py --check
DRIFT: research/DASHBOARD.md does not match canonical sources (run tools/research_dashboard.py)
DRIFT: research/dashboard.json does not match canonical sources (run tools/research_dashboard.py)
dashboard_rc=1
```

The drift is not caused by this task: a read-only `derive_metrics` comparison
shows the only difference is the TODO open-item census count
(`total_open_items` 1911 committed vs 1910 computed, and the matching sentence
in `research/DASHBOARD.md`); the generated `research/CLAIMS.md` metrics block
matches. This is unrelated census identity from the recent T11.106 work. No
generated dashboard file was written or hand-edited here. Follow-up: the
orchestrator/next dashboard refresh should reconcile `TODO.md` and run
`python3 tools/research_dashboard.py`.

## 4. Files changed

| path | change |
|---|---|
| `research/sealed/frozen.json` | refrozen at the current tree/0.5.3/Cargo.lock and release binaries |
| `research/sealed/artifacts/sha256/f76ed0e5….xz` | new tool-generated content-addressed `emit` blob (1,726,228 B) |
| `research/sealed/artifacts/sha256/be426c57….xz` | new tool-generated content-addressed `emit_x86` blob (1,739,376 B) |
| `tests/xcii228_sealed_freeze.rs` | removed stale expected-red `#[ignore]`/comments from both freeze tests |
| `tools/cap.sh` | added `elapsed_s` to summary prefix compatibly; optional `TEKMERION_CAP_LEDGER` JSONL |
| `tools/session_budget.py` | new ledger summariser / receipt block writer / `--check` |
| `tools/test_session_budget.py` | new stdlib unit tests (14 tests) |
| `research/receipts/xcii654-freeze-harness.md` | this receipt |
| `research/receipts/xcii654b-session-budget-erratum.md` | historical counts/time erratum |

No files were changed under `src/**`, Cargo files, `TODO.md`, `README.md`,
`CHANGELOG.md`, coverage/evidence-dimension ledger cells, historical receipts
XCII.632/637/638, `research/DASHBOARD.md`, `research/dashboard.json`,
`research/CLAIMS.md`, or tracked `.bench/` scratch. Temp demo files live under
`/tmp`.

## 5. Limits and honesty

* This task ran no sealed target and makes no new kernel-verdict, coverage,
  admission or construction claim. The refreeze changes the construction
  descriptor only; the trusted logical base is unchanged.
* Historical receipts XCII.632/637/638 are untouched; the erratum records only
  counts derivable from persisted `cap.sh:` lines/logs and states explicitly
  when wall-clock elapsed is not recoverable.
* The historical `engine_freeze_match` cells remain as recorded; no cell was
  hand-edited and no sanctioned in-place refresh exists for that column.
* The dashboard drift pre-exists/arises from the TODO census count, not from the
  freeze or harness changes, and generated docs were not edited.
* The automatic receipt footer is proven on the `/tmp` demonstration; future
  receipts must set `TEKMERION_CAP_LEDGER` for the round and run
  `tools/session_budget.py --ledger … --receipt …`. This receipt's own early
  commands did not use a ledger (the build predates the `cap.sh` change), so no
  automatic footer is asserted for this task's retroactive total.
