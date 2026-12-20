# T11.131.4 — Port evidence store, mathematical transaction and failed-construction benchmark tooling to Rust

- **Task:** T11.131.4. Native Rust ports of `tools/evidence_store.py`,
  `tools/mathematical_transaction.py` and
  `tools/failed_construction_benchmark.py` (the 3 files of subsystem
  `evidence-benchmark` in `research/rust-port-inventory.md`).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `61bbf8ab` at the start of this increment. Changes remain in the working tree
  for orchestrator publication.
- **Language:** Rust only. No `.py` file was created, modified or deleted
  (`git status --short -- '*.py'` is empty in
  `research/receipts/t11_131_4-measurements/baseline_and_protected_paths.txt`).
  No new crate dependency was added; builds ran offline. The native binaries do
  not invoke Python. Codecs use installed system binaries (`zstd`, `xz`,
  `gzip`) and the SQLite index uses the installed system `libsqlite3` C API
  through FFI (no new crate); versions and format boundaries are recorded below.
- **Measurement directory:** `research/receipts/t11_131_4-measurements/`; all
  committed fixture and measurement blobs are below 8,388,608 B (largest
  fixture blob is 165,151 B, the committed synthetic FCB log; sizes and SHA-256
  are in `fixture_sizes_and_sha256.txt`).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` remains
  0 lines; no protected ledger, answer text, decision, frozen evidence,
  historical receipt, generated `research/axis-a/*`, `.ots` anchor or Python
  source was modified.

## 1. Files added / changed

Rust modules and binaries:
- `src/tools/evidence_store.rs` + `src/bin/evidence_store.rs`
- `src/tools/mathematical_transaction.rs` + `src/bin/mathematical_transaction.rs`
- `src/tools/failed_construction_benchmark.rs` + `src/bin/failed_construction_benchmark.rs`

Rust wiring and inventory:
- `src/tools/mod.rs` — wired the three modules.
- `src/tools/port_inventory.rs` — added this receipt, measurement directory,
  integration test and fixture directory to the caller-scan excludes (matching
  prior increments so the inventory is a fixed point).
- `research/rust-port-inventory.overrides.json` — marked the three files
  `ported` with this receipt and exact parity/format notes.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md` —
  regenerated with `port_inventory --write`; `port_inventory --check` is clean.

Tests and recorded fixtures:
- `tests/t11_131_4_evidence_benchmark_tools.rs` — 15 integration tests covering
  all three tools, Python-recorded fixture parity, refusals/error paths,
  bounded streaming summaries, index/lookup/stale-index, corruption, rollback,
  transaction invariants, benchmark invariants and FCB gate mutations. These
  tests invoke only Rust binaries/modules and run without a Python runtime.
- `tests/fixtures/t11_131_4/` — compact fixtures recorded from the Python
  prototypes while they remain present: evidence store inputs, a Python-built
  zstd store with Python-built SQLite index, codec stores (`none`, `xz`,
  `gzip`, `zstd`), recorded Python `verify`/`stats`/`lookup`/`analyze` outputs,
  transaction `ingest` and small-benchmark JSON/stdout, FCB synthetic/bad logs
  with expected JSON/stdout/exit codes, and the expected HOL script SHA-256.

## 2. Ported modules and parity

| Python source | Rust owner | Parity / boundaries |
|---|---|---|
| `tools/evidence_store.py` | `src/tools/evidence_store.rs` + bin | Native Gear CDC chunker (identical chunk digests/boundaries), canonical manifest bytes identical to the Python fixture, lossless pack/get round-trip, dedup/stats, verify/object corruption/truncation/missing/manifest-tamper refusals, idempotent re-pack, overwrite/oversize/symlink/forbidden/protected-path refusals with rollback, bounded streaming JSON/JSONL summary (chunk-boundary invariant, non-finite tokens, truncated schema/key/numeric bounds), analyze from path or store, index/lookup with stale-index refusal. Python fixture store and codec stores are verified/restored natively; a Rust-built store verifies under Python and a Rust-built SQLite index is readable by Python `lookup`. Codec compressed-object bytes and SQLite file bytes are not claimed byte-identical to Python stdlib (boundaries in §3); manifests and query semantics match. |
| `tools/mathematical_transaction.py` | `src/tools/mathematical_transaction.rs` + bin | Native weak-interned content-addressed immutable DAG, persistent path-copied treap snapshots, scoped arenas with close refusal, bounded compact obstruction records/ledger (≤1024 B, 12 stats, key regex), bounded LRU cache + weak interning, resource scheduler admission and fail-closed host-memory gate, verified-commit witness/rejection, nested-commit refusal, snapshot restore/tamper/fingerprint refusals, benchmark suite and failed-construction report ingestion. Ingest JSON and stdout match the recorded Python output byte-for-byte; small-benchmark non-dynamic fields and stdout match; dynamic timing/host-memory fields excluded from equality. Runtime boundary: Rust has no Python GC, so `input.gc_was_enabled=false` while the schema/zero-collection fields are preserved. |
| `tools/failed_construction_benchmark.py` | `src/tools/failed_construction_benchmark.rs` + bin | Native FCB/TEK_MEM parser (HOL prompt/cap lines), linear regressions, case summaries, failure classification, mixed drop/retain and abandoned-vs-legitimate analysis, fail-closed tolerance gate, compact table/summary formatting, script assembler (reads the existing OCaml driver/probe/shim and `FWD_CERT_STANDALONE` block read-only), and `cap.sh` runner. Parse-only JSON/stdout/exit codes (0 pass, 3 gate fail, 2 parse/runner error) match recorded Python fixtures byte-for-byte; assembled script SHA-256 matches Python. Full HOL benchmark execution was not run in this increment (heavy kernel run); parser/gate/script parity was tested on the recorded synthetic logs and real source files. `source_hashes` names the native Rust module rather than the Python prototype. |

No component is left pending or blocking: all three tools have native
implementations and tests. The boundaries below are documented parity limits,
not claimed byte parity.

## 3. Codec / format notes

- `none`: native identity.
- `zstd`: system `/usr/bin/zstd` v1.6.0; compress `zstd [--ultra] -<level> -q -c`
  (negative levels via `--fast=N`), decompress `zstd -d -q -c`.
- `xz`: system `/usr/bin/xz` 5.8.5 (liblzma 5.8.5); compress `xz -<level> -c`,
  decompress `xz -d -c`.
- `gzip`: system `/usr/bin/gzip` 1.15; compress `gzip -n -<level> -c`,
  decompress `gzip -d -c`.
- Cross-compatibility verified in both directions: system decoders decompress
  Python stdlib frames and Python stdlib decoders decompress system frames; the
  committed Python codec stores (`none`/`xz`/`gzip`/`zstd`) verify and restore
  under Rust. **Not claimed:** compressed object byte streams are byte-identical
  to Python `compression.zstd`/`lzma`/`gzip` output (header/level implementation
  differences were observed). The store manifest records only uncompressed
  chunk digests/sizes, codec and level, and is byte-identical to the Python
  manifest fixture; integrity/round-trip is checked on uncompressed content.
- SQLite index: FFI to system `libsqlite3.so` 3.55.0 (same version reported by
  Python `sqlite3.sqlite_version`). Schema, metadata and rows match Python's
  schema; Python `lookup` reads the Rust-built index and Rust `lookup` reads the
  Python-built fixture index. **Not claimed:** the SQLite file bytes are
  byte-identical (`cmp` differs at byte 106 onward; same 57,344-byte size on the
  fixture); parity is semantic/query-level.
- `media_type_for`: Python's explicit `.jsonl`/`.ndjson`/`.json`/`.md`/text
  rules are preserved, with a native extension map plus `/etc/mime.types`
  fallback; Python's full built-in mimetypes table is not embedded, so exotic
  extensions absent from `/etc/mime.types` fall back to
  `application/octet-stream`.

## 4. Measurements

- **Bounded streaming JSONL analysis** (`streaming_bounded_memory.txt`): a
  generated 76,888,890-byte JSONL file (1,500,000 lines) was analyzed by
  `target/debug/evidence_store analyze ... --max-input-bytes 200000000` under
  `tools/cap.sh --timeout 300 1G --`. Actual `cap.sh` line:
  `cap.sh: group=3995900 rc=0 sampled_group_peak_rss_kb=4604
  max_process_vmhwm_kb=4604 elapsed_s=9.969`; summary reported
  `bytes_read=76888890`, `records=1500000`, `numbers=4500000`,
  `objects=1500000`, `distinct_keys=3`, no truncation. Peak process RSS was
  4,604 KB for a 76.9 MB input, demonstrating bounded streaming rather than
  whole-file loading.
- **Compact real fixture data** (`evidence_store_real_fixture.txt`): packed
  `research/rust-port-inventory.md` (51,072 B), `research/rust-port-inventory.json`
  (374,803 B) and `research/receipts/t11_131_3-rust-measurement-tools.md`
  (14,793 B) with native zstd: 440,668 input bytes, 6 chunks, 55,460 stored
  object bytes, compression ratio 7.945690587811035, manifest 1,860 B,
  `verify ok=True`, `within_commit_limit=true`. Streaming analysis of the
  real 374,803-byte inventory JSON completed (9,474-byte summary).
- **Parity measurements**: manifest SHA-256 matches Python fixture
  (`afa57940e377b771e5df7858d12ce2ddeb45f6fd214563a05529bae45c42fa1f`);
  ingest JSON matches Python byte-for-byte
  (`6f27cfc91c458fa09655dc744eec6adbe6fa746dbf075a12517e777455c9bad4`);
  parse-only good/bad JSON matches Python byte-for-byte
  (`7eaaedd183810b9f2b331ae657c05ecc385811a49eb782f8821104a026e8f53d`,
  `6a63b78711a18d94fe927acbc54d122312e69211e3abbc34a936c5b2a5d1ada8`);
  script hash fixture matches the native assembler.

## 5. Actual commands and outputs

`free -g` before builds/runs (`free_g.txt`, also in `cargo_build_bins.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          72          44           0           8          52
Swap:            125         112          13
```

System tool versions (`codec_and_system_versions.txt`):

```
$ which zstd xz gzip sqlite3
/usr/bin/zstd
/usr/bin/xz
/usr/bin/gzip
/usr/bin/sqlite3
$ zstd --version
*** Zstandard CLI (64-bit) v1.6.0, by Yann Collet ***
$ xz --version
xz (XZ Utils) 5.8.5
liblzma 5.8.5
$ gzip --version
gzip 1.15
$ sqlite3 --version
3.55.0 2026-12-07 14:18:39 c63252be05c68d554991a6c822b67595ea358916c16f2c27d1c611000e56alt1 (64-bit)
$ python3 --version
Python 3.14.10
```

Build (`cargo_build_bins.txt`):

```
$ tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline
...
warning: `tekmerion` (lib) generated 30 warnings (run `cargo fix --lib -p tekmerion` to apply 14 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=3997586 rc=0 sampled_group_peak_rss_kb=28456 max_process_vmhwm_kb=28456 elapsed_s=0.041
rc=0
```

Rust tests (`cargo_test_new.txt`):

```
$ tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_4_evidence_benchmark_tools
running 15 tests
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
rc=0
$ ... cargo test --offline --lib evidence_store
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1291 filtered out; finished in 0.00s
rc=0
$ ... cargo test --offline --lib mathematical_transaction
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1294 filtered out; finished in 0.01s
rc=0
$ ... cargo test --offline --lib failed_construction_benchmark
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1294 filtered out; finished in 0.00s
rc=0
```

Existing relevant Rust tests (`cargo_test_existing_relevant.txt`):

```
$ ... cargo test --offline --lib port_inventory
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1290 filtered out; finished in 0.00s
rc=0
$ ... cargo test --offline --test t11_131_0_1_inventory_foundation
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
rc=0
```

Original Python unit tests remain green as the parity baseline (run only as
existing tooling; the Rust tests do not invoke Python — `python_original_unittests.txt`):

```
$ python3 -m unittest tests.test_evidence_store tests.test_mathematical_transaction tests.test_failed_construction_benchmark
Ran 40 tests in 0.158s
OK
rc=0
```

Inventory (`port_inventory_write_check.txt`):

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=377873 markdown_bytes=51069
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=377873 markdown_bytes=51069
rc=0
```

Evidence store demos (`evidence_store_parity_demos.txt`):

```
$ target/debug/evidence_store pack .bench/t11_131_4/es_demo_rust <4 fixture inputs> --workload unit --kind fixture --ref receipt:test --chunk-min 512 --chunk-avg-bits 9 --chunk-max 2048
packed tests/fixtures/t11_131_4/evidence_store/input/small.txt bytes=12 chunks=1 sha256=a948904f2f0f479b8f8197694b30184b0d2ed1c1cd2a1ec0fb85d299a192a447
packed tests/fixtures/t11_131_4/evidence_store/input/multi.bin bytes=14000 chunks=10 sha256=07a8eba87c4dfc914459821bcbee002b9000a8ce47f926813fe75a8d35c70e98
packed tests/fixtures/t11_131_4/evidence_store/input/text.json bytes=2660 chunks=4 sha256=0337946ccc4eea0b7bc6546732a1d0913bcc00e2c838cccbe2930dd85015b930
packed tests/fixtures/t11_131_4/evidence_store/input/empty.bin bytes=0 chunks=0 sha256=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
manifest_sha256=afa57940e377b771e5df7858d12ce2ddeb45f6fd214563a05529bae45c42fa1f manifest_bytes=3112 entries=4 changed=True
rc=0
$ cmp .bench/t11_131_4/es_demo_rust/manifest.json tests/fixtures/t11_131_4/evidence_store/python_store/manifest.json
cmp_rc=0
$ target/debug/evidence_store verify tests/fixtures/t11_131_4/evidence_store/python_store
verify ok=True entries=4 objects=15 bytes=16672 orphans=0 errors=0 manifest_sha256=afa57940e377b771e5df7858d12ce2ddeb45f6fd214563a05529bae45c42fa1f
rc=0
$ python3 tools/evidence_store.py verify .bench/t11_131_4/es_demo_rust
verify ok=True entries=4 objects=15 bytes=16672 orphans=0 errors=0 manifest_sha256=afa57940e377b771e5df7858d12ce2ddeb45f6fd214563a05529bae45c42fa1f
rc=0
$ target/debug/evidence_store index .bench/t11_131_4/es_demo_rust
index path=.bench/t11_131_4/es_demo_rust/index.sqlite3 bytes=57344 entries=4 manifest_sha256=afa57940e377b771e5df7858d12ce2ddeb45f6fd214563a05529bae45c42fa1f
rc=0
```

Transaction demos (`transaction_parity_demos.txt`):

```
$ target/debug/mathematical_transaction ingest-benchmark --report research/receipts/t11_126_6-measurements/failed_construction_benchmark.json --out .bench/t11_131_4/tx_ingest.json
report: research/receipts/t11_126_6-measurements/failed_construction_benchmark.json sha256=ee4f8995463281a442ac35d09f6696d07a2a967b25e501f551ea4b7b9b7c71bd
gate_passed=True cases=14 committed=9 rejected=0 obstruction_cases=14
failure_events_represented=22321 ledger_records=14 ledger_bytes=12978 obstruction_max_bytes=942/1024
max_abandoned_live_delta_bytes=336 tolerance=2097152 max_legitimate_live_delta_bytes=10800064 max_fail_msg_bytes=77
restore_verified=100/100 committed_entries=10 reachable_nodes=19
rc=0
$ cmp .bench/t11_131_4/tx_ingest.json tests/fixtures/t11_131_4/transaction/ingest_expected.json
cmp_rc=0
$ target/debug/mathematical_transaction bench --n-list 1,10,50 --spec-depth 4 --commit-n 5 --restore-iterations 5 --ledger-records 8 --out .bench/t11_131_4/tx_bench.json
failure rollback: N=1:delta_nodes=0,delta_bytes=0,discarded=5,obs_B=731 N=10:delta_nodes=0,delta_bytes=0,discarded=50,obs_B=731 N=50:delta_nodes=0,delta_bytes=0,discarded=250,obs_B=731
obstruction ledger: records=1 bytes=731 occurrences=61 max_record_bytes=731 byte_slope=0.000 node_slope=0.000
verified commit: n=5 entries=2 reachable_nodes=58 retained_growth=9
verified commit rejection: 5/5 rejected committed_unchanged=True
snapshot isolation: tx1_sees_tx2=False tx2_sees_tx1=False committed_unchanged=True shared_base=49/49
snapshot restore: 5/5 verified final_delta_nodes=0 max_abs_delta=0 slope=0.000
bounded cache: entries=64/64 bytes=5440/65536 evictions=1936 outer_live=0
admission: refusals=1 peak=800000/1000000 live_legacy=allow live_reserve=allow
gc: disabled_during_measurement=True collections_delta=0 forced_gc_calls=0
rc=0
non_dynamic_equal= True
rust_gc= {'collections_delta': 0, 'disabled_during_measurement': True, 'forced_gc_calls': 0} rust_gc_was_enabled= False
```

Failed-construction benchmark demos (`failed_construction_benchmark_demos.txt`):

```
$ target/debug/failed_construction_benchmark --parse-only tests/fixtures/t11_131_4/benchmark/synth.log --out .bench/t11_131_4/fcb_synth.json
... gate: PASS (tolerances: {"max_fail_message_bytes": 1024, "max_legit_bytes_per_retained_theorem": 4194304, "max_live_bytes_per_failure": 512, "max_restore_abs_delta_bytes": 2097152, "max_restore_slope_bytes_per_cycle": 512, "max_total_live_bytes": 2097152})
rc=0
$ cmp .bench/t11_131_4/fcb_synth.json tests/fixtures/t11_131_4/benchmark/expected_synth.json
cmp_rc=0
$ target/debug/failed_construction_benchmark --parse-only tests/fixtures/t11_131_4/benchmark/bad.log --out .bench/t11_131_4/fcb_bad.json
... gate: FAIL ...
  GATE FAIL: fail_100: retained live delta 10000000 B > 2148352 B
  GATE FAIL: failed-construction live slope 104654.65 B/failure > 512 B/failure
rc=3
$ cmp .bench/t11_131_4/fcb_bad.json tests/fixtures/t11_131_4/benchmark/expected_bad.json
cmp_rc=0
```

Streaming bounded-memory run (`streaming_bounded_memory.txt`):

```
$ tools/cap.sh --timeout 300 1G -- target/debug/evidence_store analyze .bench/t11_131_4/big.jsonl --max-input-bytes 200000000
cap.sh: preflight memory available_gb=53 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
cap.sh: group=3995900 rc=0 sampled_group_peak_rss_kb=4604 max_process_vmhwm_kb=4604 elapsed_s=9.969
  "bytes_read": 76888890,
    "max_depth": 2,
    "numbers": 4500000,
    "objects": 1500000,
  "distinct_keys": 3,
  "format": "jsonl",
  "records": 1500000,
  "schema": "tekmerion.evidence-stream-summary/1",
  "source_sha256": "65c320de84cce1321984bcd494cbfeba51233a05b181cd8d9f65c08eaf28d40a",
```

Receipt lint (run with existing `tools/receipt_lint.py`; output in
`python_receipt_lint.txt`):

```
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

`git diff --stat` (`git_diff_stat.txt`):

```
 research/rust-port-inventory.json           | 124 +++++++++++++++-------------
 research/rust-port-inventory.md             |  30 +++----
 research/rust-port-inventory.overrides.json |  15 ++++
 src/tools/mod.rs                            |   3 +
 src/tools/port_inventory.rs                 |   4 +
 5 files changed, 102 insertions(+), 74 deletions(-)
```

## 6. Remaining notes / next step

- No parity blocker exists for the three ported tools. The full HOL Light
  failed-construction benchmark run was not executed here (it is a heavy kernel
  run; the existing recorded report is ingested byte-identically and parse-only
  synthetic logs/script assembly/gates were verified). If a fresh real HOL run
  is desired, run under `tools/cap.sh`, one target at a time, and record the
  resulting report separately.
- System codecs (`zstd`, `xz`, `gzip`) and `libsqlite3` are runtime
  dependencies of their respective features; they are installed on this host
  (versions recorded above). If a future environment lacks `libsqlite3.so`,
  the binary link/runtime needs that system library (or a reviewed pure-Rust
  alternative in a later task).
- Next increment: T11.131.8 can migrate the Python tests/callers and remove the
  prototype `.py` files only after the dependency scan proves no live Python
  caller remains.
