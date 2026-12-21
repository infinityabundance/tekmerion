# T11.131.7i — native Rust ports of the final non-test T11.131.7 Python tools

Task: T11.131.7i. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Starting commit observed was `fa38500e` (`T11.131.7h: port third experiments batch to Rust`).
The branch and HEAD were left as found; changes remain in the working tree for
orchestrator publication.

Python was used only as a read-only prototype oracle while recording fixtures and for the
existing `tools/receipt_lint.py`. No `.py` file was added, edited, or deleted; no committed
fixture or test invokes Python at runtime; the native tools require no Python runtime. No
proof/HOL/kernel build, network access, protected path, or real discovery/receipt input write
was performed.

## Deliverables

Native Rust modules under `src/tools/` and binaries under `src/bin/`:

- `src/tools/go_addmulvvw_oracle.rs` + `src/bin/spec_go_addmulvvw_oracle.rs`
  (`research/specs/go_addmulvvw_oracle.py`).
- `src/tools/godiff_compare.rs` + `src/bin/spec_godiff_compare.rs`
  (`research/specs/godiff/compare.py`).
- `src/tools/receipts_dfs.rs` + `src/bin/receipts_check53leaves.rs` +
  `src/bin/receipts_dfs53.rs`
  (`research/receipts/t11_126_11-measurements/check53leaves.py` and `dfs53.py`).
- `src/tools/discovery_build_manifest.rs` + `src/bin/discovery_build_manifest.rs`
  (`tekmerion-discovery-001/build_manifest.py`).

Wiring and inventory fixed point:

- `src/tools/mod.rs` declares the four new modules.
- `src/tools/port_inventory.rs` excludes this task's receipt, measurements, test and fixture
  directory from caller scanning.

Tests and recorded fixtures:

- `tests/t11_131_7i_specs_receipts_discovery_tools.rs` — 5 Rust integration tests covering
  all five-port surfaces, Python-recorded parity, refusal classes and path safety. No Python
  is invoked; discovery write-mode tests use temporary copies only.
- `tests/fixtures/t11_131_7i/` — 37 files, 116,649 bytes total, largest 44,739 bytes
  (`run11_dump.txt`); every blob is below 8,388,608 bytes. Fixture sizes and SHA-256 digests
  are in `research/receipts/t11_131_7i-measurements/fixture_sizes.txt`; all new fixture,
  measurement and receipt blobs are checked in `new_blob_sizes.txt` (largest 75,611 bytes,
  `over_limit_lines=0`).
- Inventory `research/rust-port-inventory.overrides.json` marks all five scoped rows
  `ported` with this receipt. Regenerated inventory reports `files=322`,
  `status_counts` `ported=200` and `pending=122` (was `ported=195`, `pending=127`).

## Parity matrix

| Python prototype | Native Rust | Recorded parity evidence |
|---|---|---|
| `research/specs/go_addmulvvw_oracle.py` | `go_addmulvvw_oracle.rs` + `spec_go_addmulvvw_oracle` | Python-compatible MT19937 seeding/getrandbits/randrange; exact BigInt checks of all four recurrences; exhaustive small-radix corpus (388,948 trials); radix-2^64 boundary corpus (2,736 trials); capacity witnesses. Recorded `--trials 3` and `--trials 2 --seed 7` outputs match byte-for-byte (`oracle_trials3.txt`, `oracle_trials2_seed7.txt`); `--trials 0` also matched Python during fixture recording. Argparse invalid/unknown argument exit code 2 preserved. |
| `research/specs/godiff/compare.py` | `godiff_compare.rs` + `spec_godiff_compare` | Deterministic JSONL per-case comparison using the native oracle. Recorded ok (8 cases, 0 mismatches, rc=0), 2 mismatches (rc=1), length mismatch, unknown kind and usage outputs match Python stdout/stderr/exit codes; forbidden proof/ML paths refused before open. |
| `research/receipts/t11_126_11-measurements/check53leaves.py` | `receipts_dfs.rs` + `receipts_check53leaves` | Native exact-rational dump parser, propagation, unit elimination, sparse RREF and exact simplex feasibility, plus leaf DFS. Output on `run7_dump.txt` matches the recorded Python `run53_leaf_feasibility.txt` byte-for-byte (SHA-256 `aa943dfe...`), including both `leaf-constbad` LP verdicts and the full leaf list. |
| `research/receipts/t11_126_11-measurements/dfs53.py` | `receipts_dfs.rs` + `receipts_dfs53` | Same model plus the `sim51.py` top-level split-bit lines and bounded DFS. Output on `run11_dump.txt` matches recorded Python output after normalizing only the volatile `time` field (`nodes 15 maxdepth 4 leaves 4`, `Counter({'closed': 2, 'constbad': 2})`, same leaf/pin ordering). |
| `tekmerion-discovery-001/build_manifest.py` | `discovery_build_manifest.rs` + `discovery_build_manifest` | Python-recorded temp-repo scenarios in `discovery/expected.json`: build with tactic present/absent, receipt fallback, missing malformed capture refusals, verify OK/-v/mismatch/missing artefact/input mismatch/absent input/sealed mismatch/absent sealed tactic. stdout/stderr/exit codes match; `inputs/inputs.json` matches byte-for-byte; `manifest.json` matches byte-for-byte after normalizing only `generated_utc`. Escaping artefact paths are refused by native path-safety hardening. |

Implementation notes and honest limits:

- `check53leaves.py` and `dfs53.py` depended on scratch Python modules
  `.bench/t11_126_11/sim51.py` and `.bench/t11_126_10/lp.py`; the native port replaces both
  with Rust code and reads only the dump file. As a native CLI extension both binaries accept
  an optional positional dump path; defaults remain the prototypes' paths
  (`.bench/t11_126_11/run7_dump.txt` for `check53leaves`, `.bench/t11_126_11/run11_dump.txt`
  for `dfs53`). Extra arguments exit 2; forbidden proof/ML paths and unreadable dumps exit 1;
  no files are written.
- The exact rational simplex in `receipts_dfs.rs` uses Python-Fraction-style cross
  cancellation and takes about 25 s for both leaves in debug/test builds; outputs are exact
  and test runtime is bounded (new integration target finished in 24.67 s).
- `godiff/compare.py`'s traceback cases (malformed JSON/JSONL exceptions) are reported as
  controlled exit-1 errors in Rust; all normal comparison/refusal outputs are byte-matched.
- Discovery tests never touch the real `tekmerion-discovery-001` tree; all build/verify runs
  use temporary copies with `TEKMERION_REPO_ROOT` set. Root resolution prefers
  `TEKMERION_REPO_ROOT`, then a cwd containing `tekmerion-discovery-001`, then the crate root.

## Commands and verbatim outputs

`free -g` before builds (`research/receipts/t11_131_7i-measurements/free_g_before_build.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          63          56           0           6          61
Swap:            125         125           0
```

`free -g` before tests (`research/receipts/t11_131_7i-measurements/free_g_before_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          63          56           0           7          62
Swap:            125         125           0
```

Scoped build of the five new binaries under the 8G cap (full log
`cargo_build_scoped.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --message-format=short --bin spec_go_addmulvvw_oracle --bin spec_godiff_compare --bin receipts_check53leaves --bin receipts_dfs53 --bin discovery_build_manifest
    Finished `dev` profile [unoptimized] target(s) in 13.10s
cap.sh: group=2536545 rc=0 sampled_group_peak_rss_kb=3802960 max_process_vmhwm_kb=3780064 elapsed_s=13.122
rc=0
```

Full crate `cargo build --offline` under the same 8G cap (full log `cargo_build_full.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 9.11s
cap.sh: group=2537637 rc=0 sampled_group_peak_rss_kb=7186568 max_process_vmhwm_kb=363044 elapsed_s=9.532
rc=0
```

Inventory regeneration and check (logs `port_inventory_write.txt`, `port_inventory_check.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=453823 markdown_bytes=50872
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
cap.sh: group=2573292 rc=0 sampled_group_peak_rss_kb=7160 max_process_vmhwm_kb=8412 elapsed_s=2.433
rc=0

$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=453823 markdown_bytes=50872
cap.sh: group=2573464 rc=0 sampled_group_peak_rss_kb=7148 max_process_vmhwm_kb=8412 elapsed_s=1.165
rc=0
```

Parity/demo commands on compact fixtures (full transcript `parity_demos.txt`). Oracle, godiff,
check53 and discovery excerpts:

```text
$ target/debug/spec_go_addmulvvw_oracle --trials 3
rc=0
random_trials_ok 84
...
exhaustive_trials_ok addmulvvw 38632
exhaustive_trials_ok addvv 4772
exhaustive_trials_ok muladdvww 9080
exhaustive_trials_ok addmulvvww 336464
exhaustive_trials_ok_total 388948
boundary_trials_ok addmulvvw 576
boundary_trials_ok addvv 144
boundary_trials_ok muladdvww 288
boundary_trials_ok addmulvvww 1728
boundary_trials_ok_total 2736
AWW_bound_witnesses B=2^64 N=4
  m = 0x0 c = 0x1 c_max = min(m+1,B-1) = 0x1 attains m+1: True
  m = 0x1 c = 0x2 c_max = min(m+1,B-1) = 0x2 attains m+1: True
  m = 0xfffffffffffffffe c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: True
  m = 0xffffffffffffffff c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: False
aggregate_trials_ok 392020
OK

$ sha256sum .bench/t11_131_7i/demo_outputs/oracle_t3.out tests/fixtures/t11_131_7i/oracle_trials3.txt
9c40540ad42d771781c72f91320781dd8905e0d6cb858948c9f494bc1a83cc50  .bench/t11_131_7i/demo_outputs/oracle_t3.out
9c40540ad42d771781c72f91320781dd8905e0d6cb858948c9f494bc1a83cc50  tests/fixtures/t11_131_7i/oracle_trials3.txt

$ target/debug/spec_godiff_compare tests/fixtures/t11_131_7i/godiff/cases.jsonl tests/fixtures/t11_131_7i/godiff/results_ok.jsonl
rc=0
differential_cases 8 mismatches 0

$ target/debug/spec_godiff_compare tests/fixtures/t11_131_7i/godiff/cases.jsonl tests/fixtures/t11_131_7i/godiff/results_bad.jsonl
rc=1
MISMATCH addmulvvw {'kind': 'addmulvvw', 'n': 1, 'x': ['ff'], 'y': 'ff', 'z': ['ff']} {'z': ['ff01'], 'c': '0'}
MISMATCH muladdvww {'kind': 'muladdvww', 'n': 4, 'x': ['ffffffffffffffff', 'ffffffffffffffff', 'ffffffffffffffff', 'ffffffffffffffff'], 'y': 'ffffffffffffffff', 'r': 'ffffffffffffffff'} {'z': ['0', '0', '0', '0'], 'c': '0'}
differential_cases 8 mismatches 2

$ target/debug/receipts_check53leaves tests/fixtures/t11_131_7i/run7_dump.txt
rc=0
ia 265 limbs [19, 15, 11, 8, 5, 1] ['&(val sum_s190)', '&(val sum_s192)', '&(val sum_s195)', '&(val sum_s196)', '&(val sum_s197)', '&(val sum_s198)']
ia rows 1
free_set 6 [(231, '&(val a_4)'), (233, '&(val a_3)'), (235, '&(val a_2)'), (238, '&(val a_1)'), (241, '&(val a_0)'), (253, '&(val a_5)')]
reconstructed residual vs dump: True True terms 23
('leaf-constbad', {66: 1, 175: 0, 191: 1}) vars 295 rows 394 nf 24 cons 590 feasible? False cert? True
('leaf-constbad', {66: 1, 175: 1}) vars 295 rows 394 nf 24 cons 590 feasible? False cert? True
leaves [('contra', {66: 0, 175: 0, 191: 0}, 3), ('closed', {66: 0, 175: 0, 191: 1}, 3), ('closed', {66: 0, 175: 1}, 2), ('contra', {66: 1, 175: 0, 191: 0}, 3), ('constbad', {66: 1, 175: 0, 191: 1}, 3), ('constbad', {66: 1, 175: 1}, 2)]

$ sha256sum .bench/t11_131_7i/demo_outputs/check53.out tests/fixtures/t11_131_7i/check53_expected.txt
aa943dfe5a124db7185a8e54b4a07da46c8b23a600ac148a23513b0ecdb18fc1  .bench/t11_131_7i/demo_outputs/check53.out
aa943dfe5a124db7185a8e54b4a07da46c8b23a600ac148a23513b0ecdb18fc1  tests/fixtures/t11_131_7i/check53_expected.txt

$ target/debug/receipts_dfs53 tests/fixtures/t11_131_7i/run11_dump.txt
rc=0
...
result ((((('contra',), ('closed',)), ('contra',)), ('closed',)), (((('contra',), ('constbad',)), ('contra',)), ('constbad',))) nodes 15 maxdepth 4 leaves 4 time 1.26
Counter({'closed': 2, 'constbad': 2})
closed 4 {66: 0, 218: 0, 220: 0, 234: 1}
closed 2 {66: 0, 218: 1}
constbad 4 {66: 1, 218: 0, 220: 0, 234: 1}
constbad 2 {66: 1, 218: 1}

$ diff -u .bench/t11_131_7i/demo_outputs/dfs53.expected.norm .bench/t11_131_7i/demo_outputs/dfs53.norm
normalized_diff_rc=0

$ env TEKMERION_REPO_ROOT=.bench/t11_131_7i/demo_discovery/repo target/debug/discovery_build_manifest
rc=0
manifest: wrote manifest.json (7 artefacts, sealed subgoals=5, snapshot=333333333333)
inputs: object=8513d39d49fa query=45b71e7f43dc

$ sha256sum .bench/t11_131_7i/demo_discovery/repo/tekmerion-discovery-001/inputs/inputs.json .bench/t11_131_7i/demo_discovery/repo/tekmerion-discovery-001/manifest.json
762d2b775ab28b4bcacf203fa88f24dce41ec6daa91e3b4735e61996958d9902  .bench/t11_131_7i/demo_discovery/repo/tekmerion-discovery-001/inputs/inputs.json
ba9a95cf864b18bef07bff8c1983c115fa396b11d4dc5de5aafdb54b76d9f1eb  .bench/t11_131_7i/demo_discovery/repo/tekmerion-discovery-001/manifest.json

$ env TEKMERION_REPO_ROOT=.bench/t11_131_7i/demo_discovery/repo target/debug/discovery_build_manifest --verify
rc=0
sealed artefact OK: .bench/xcii185/final/emitted.tactic cf0a04ff8d377918fe1bb5c5ce4779acd5c5229ce8529a4bb571a7ce54d1d79f 23
snapshot recorded: 3333333333333333333333333333333333333333333333333333333333333333 25975 (no standalone file)
manifest verify: OK (7 artefacts)

$ env TEKMERION_REPO_ROOT=.bench/t11_131_7i/demo_discovery_refuse/repo target/debug/discovery_build_manifest
rc=1
--- stderr ---
build_manifest: cannot find CAPTURE_OUTCOME in .bench/xcii185/final/capture.log or research/receipts/xcii185-inner-premises.md
```

New Rust integration tests (full log `cargo_test_new.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7i_specs_receipts_discovery_tools
running 5 tests
test godiff_compare_matches_recorded_python_outputs ... ok
test discovery_build_manifest_matches_recorded_python_outputs ... ok
test go_addmulvvw_oracle_matches_recorded_python_outputs ... ok
test receipts_dfs53_matches_recorded_python_output ... ok
test receipts_check53leaves_matches_recorded_python_output ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.67s

cap.sh: group=2557565 rc=0 sampled_group_peak_rss_kb=6957596 max_process_vmhwm_kb=359644 elapsed_s=33.422
rc=0
```

New module unit tests (`cargo_test_new_lib.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --lib go_addmulvvw_oracle
test tools::go_addmulvvw_oracle::tests::small_addmulvvw_vector ... ok
test tools::go_addmulvvw_oracle::tests::python_rng_matches_recorded_prefix ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1315 filtered out; finished in 0.00s

$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --lib receipts_dfs
test tools::receipts_dfs::tests::parses_and_roundtrips_rationals ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1316 filtered out; finished in 0.00s
```

Existing relevant Rust tests (full log `cargo_test_existing_relevant.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7a_arithmetic_experiment_tools --test t11_131_7g_experiments_batch2 --test t11_131_7h_experiments_batch3 --test t11_131_0_1_inventory_foundation
tests/t11_131_0_1_inventory_foundation.rs: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
tests/t11_131_7a_arithmetic_experiment_tools.rs: test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.00s
tests/t11_131_7g_experiments_batch2.rs: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.89s
tests/t11_131_7h_experiments_batch3.rs: test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.37s
cap.sh: group=2571565 rc=0 sampled_group_peak_rss_kb=1347900 max_process_vmhwm_kb=288596 elapsed_s=8.047
rc=0
```

`python3 tools/receipt_lint.py` (log `receipt_lint.txt`, run after this receipt was written):

```text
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
rc=0
```

`git diff --stat` (log `git_diff_stat.txt`):

```text
 research/rust-port-inventory.json           | 62 +++++++++++++++++------------
 research/rust-port-inventory.md             | 14 +++----
 research/rust-port-inventory.overrides.json | 25 ++++++++++++
 src/tools/mod.rs                            |  4 ++
 src/tools/port_inventory.rs                 |  4 ++
 5 files changed, 76 insertions(+), 33 deletions(-)
```

Protected/read-only checks:

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl

$ git diff --stat -- TODO.md research/todo-open research/axis-a research/decisions tools/bridge*.ml research/receipts/t11_126_11-measurements research/specs/go_addmulvvw_oracle.py research/specs/godiff/compare.py tekmerion-discovery-001
(empty output; no protected tracked file changed)

$ git ls-files --others --exclude-standard '*.py'
(empty output; no new Python file)
```

## Remaining blockers and next step

- No blocker for the five scoped T11.131.7 files; all are natively ported and covered by
  recorded-parity Rust tests without Python at test/runtime.
- The remaining 122 pending inventory rows are the T11.131.8 Python-test/runtime-removal
  scope and other later-phase rows; this task did not port test files or delete Python.
- Next step: orchestrator review/commit of this batch and the regenerated inventory, then
  proceed to T11.131.8 (Python test ports and dependency-scan-gated runtime removal).
