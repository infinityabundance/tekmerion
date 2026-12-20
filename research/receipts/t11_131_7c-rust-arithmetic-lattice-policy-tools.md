# T11.131.7c — Native Rust arithmetic core, product lattice, linear certificates, benchmark and policy/budget tools

- **Task:** T11.131.7c. Third batch of `T11.131.7` native Rust ports: eight
  named tools ported with recorded parity fixtures and tests
  (`modular_arith`, `product_lattice`, `linear_bound_cert`,
  `tiered_exact_arith_bench`, `sparse_linear_bench`,
  `bounded_parallel_bench`, `acceleration_policy`, `attempt_budget`). The
  remaining `T11.131.7` entries keep exact `pending` blockers in
  `research/rust-port-inventory.overrides.json`; no parity is claimed for
  pending files.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `75a19415`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new `.py` file is added and no Python source is
  modified or deleted; the native binaries invoke no Python runtime. Fixtures
  under `tests/fixtures/t11_131_7c/` are plain JSON/text/`.S` data plus
  deterministic shell stubs for the benchmark harnesses; they contain no
  `.py`/`.pyc` files.
- **Measurement directory:** `research/receipts/t11_131_7c-measurements/`.
  Fixture tree summary (`fixture_sizes_and_sha256.txt`): `files=286`,
  `total_bytes=221684`, `max_bytes=35996`, `limit_bytes=8388608`,
  `over_limit=0`, `python_files=0`.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  `git status --short -- TODO.md research/todo-* research/axis-a tools/*.py
  tools/bridge*.ml research/decisions` is empty
  (`baseline_and_protected_paths.txt`). No protected ledger, pinned
  baseline/threshold, decision, frozen sealed evidence, historical
  receipt/measurement, TODO file, proof/bridge source, Python file or answer
  text was touched.

## 1. Files added / changed

Native Rust modules under `src/tools/` (12 new):
`acceleration_policy.rs`, `attempt_budget.rs`, `bench_common.rs`,
`big_math.rs`, `bounded_parallel_bench.rs`, `instruction_sim_core.rs`,
`linear_bound_cert.rs`, `modular_arith.rs`, `product_lattice.rs`,
`py_json.rs`, `sparse_linear_bench.rs`, `tiered_exact_arith_bench.rs`.

Shared arithmetic foundation extended:
- `src/tools/arith_derive/exact_int.rs` — public exact big-integer helpers
  (`gcd_value`, `from_decimal`, `bit_length`, `is_even`, `bit_and_one`, `shl`,
  `div_rem_floor`, `floor_div`, `floor_mod`, `shr_floor`, `to_i64`, `to_u64`,
  `pow_u64`, small-limb helpers); `src/tools/arith_derive/mod.rs` exposes the
  module `pub(crate)`.
- `src/tools/big_math.rs` — arbitrary-precision `BigInt` and normalized
  `BigRat` decimal rational arithmetic for exact certificates and simplex.
- `src/tools/py_json.rs` — Python-compatible JSON value model, strict/relaxed
  parsers, arbitrary-size integer strings, numeric-key object ordering
  (`IntKeyObj`), canonical/default/pretty encoders, Python-style malformed JSON
  line/column messages, path guard/normpath/write helpers.
- `src/tools/bench_common.rs` — shared root/path/temp/subprocess/JSON/RSS
  helpers for the bounded benchmark harness ports.
- `src/tools/instruction_sim_core.rs` — native instruction-effect/simulation
  subset required by `acceleration_policy firing-control` over committed ELF
  fixtures (default context digests, llvm-objdump parse, effect decode,
  symbolic simulation and state digest). The full `instruction_sim_cache.py`
  and `lemma_cache.py` remain pending with their own inventory entries.

Native Rust binaries under `src/bin/` (8 new):
`acceleration_policy`, `attempt_budget`, `bounded_parallel_bench`,
`linear_bound_cert`, `modular_arith`, `product_lattice`, `sparse_linear_bench`,
`tiered_exact_arith_bench`.

Wiring and inventory fixed point:
- `src/tools/mod.rs` — module declarations for the new modules.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.7c
  receipt, measurements, test and fixture tree.
- `research/rust-port-inventory.overrides.json` — 8 scoped files marked
  `ported` with this receipt and parity notes; remaining `T11.131.7` files
  retain exact `pending` blockers.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` is clean
  (`port_inventory_write_check.txt`). Counts after regeneration
  (`inventory_status_counts.txt`): `status_counts {'pending': 219, 'ported':
  103}`, `T11_131_7_status {'pending': 97, 'ported': 24}`, `total_files 322`.

Tests and recorded fixtures:
- `tests/t11_131_7c_arithmetic_lattice_policy_tools.rs` — 9 integration tests
  covering the eight ported tools, byte-for-byte parity against
  Python-recorded fixtures, major modes and refusal/error paths, plus fixture
  hygiene. No Python is invoked; write-mode tests use temporary
  directories/copies only; no HOL/kernel/proof build, network or protected path
  is touched.
- `tests/fixtures/t11_131_7c/` — compact fixture roots and expected outputs
  recorded from the Python prototypes before the port (286 files, 221,684 B; no
  `.py` files).

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/modular_arith.py` | `src/tools/modular_arith.rs` + `src/bin/modular_arith.rs` | All reduction classes (pseudo-Mersenne, Solinas sparse, Barrett, wide multi-stage Barrett, Montgomery radix cancellation, generic/binary long division), extended-Euclid and binary-GCD inversion, exact certificate/checks/digests, strict JSON/digest verifier, path guard and CLI. Compact 17-case fixture covers all ops and refuses (`ok=11`, `refused=6`); `run`, `verify`, `identify`, `execute` ok/refusal and malformed/duplicate/float/guard/bad-argument paths match Python stdout/stderr/exit byte-for-byte. `--check` passes on the committed 90-case fixture (`cases=90 ok=74 refused=16 ops=11 kinds=10`). |
| `tools/product_lattice.py` | `src/tools/product_lattice.rs` + `src/bin/product_lattice.rs` | ARM64/x86 instruction decode, symbolic term/lattice pass, schedule classification (`schoolbook`, `comba`, `interleaved`, `independent_carry`), signature, deterministic splitmix64 exact-number equivalence, Karatsuba check, report and CLI. Selected recognized (`schoolbook_arm_n3`, `schoolbook_x86_n3`, `comba_arm_n3`, `square_arm_n3`, `independent_carry_arm_n3`, `interleaved_arm_n3`) and refused (`adversarial_comment`, `malformed_missing_operand`, `unaligned_load`, `unsupported_mnemonic`, `duplicate_term`, `noncontiguous_family`) fixtures match Python stdout/rc byte-for-byte. `--check` passes on the committed 30-fixture report and the full committed report was verified byte-identical during the port. |
| `tools/linear_bound_cert.py` | `src/tools/linear_bound_cert.rs` + `src/bin/linear_bound_cert.rs`, using `big_math.rs` | Exact rational simplex/Farkas witness, bound/ray derivation, certificate emission, independent verifier, native equality certificate, report and CLI. Compact 11-case fixture `run`/`verify-report` match Python byte-for-byte; `solve` plain/JSON, certificate file bytes, `verify` plain/JSON, `native`, infeasible plain/JSON refusals, missing-certificate and tampered-digest refusals match. `--check` passes (`cases=11 certified=6 refused=5 refusal_kinds=3`), and the full committed report was verified byte-identical during the port. |
| `tools/tiered_exact_arith_bench.py` | `src/tools/tiered_exact_arith_bench.rs` + `src/bin/tiered_exact_arith_bench.rs`, using `bench_common.rs` | Bounded temporary `rustc` compile/run harness for `tools/tiered_exact_arith.rs`; native deterministic small-system generation, verify/bench/isolated-mode flow, ratio computation, cachegrind-attempt parsing and report/stdout shape. Under deterministic stub `rustc`/tool/valgrind fixtures the report (35,996 B) and stdout match Python byte-for-byte; missing-`rustc` rc=1 and bad-argument rc=2 refusals are covered. Tests run no real benchmark; real timings/VmHWM/cachegrind fields remain host-dependent exactly as in Python. |
| `tools/sparse_linear_bench.py` | `src/tools/sparse_linear_bench.rs` + `src/bin/sparse_linear_bench.rs` | Bounded temporary `rustc` harness for `tools/sparse_linear_cert.rs` and `tools/native_arith_check.rs`; native deterministic synthetic integer/rational system generation, bench/equiv/solve/verify flow, isolated RSS and native-check reporting. Under deterministic stub `rustc`/tools fixtures the report (12,299 B) matches Python byte-for-byte, stdout matches after the temporary out path, and missing-`rustc` rc=1 refusal is covered. No real benchmark is run. |
| `tools/bounded_parallel_bench.py` | `src/tools/bounded_parallel_bench.rs` + `src/bin/bounded_parallel_bench.rs` | Bounded temporary `rustc` harness for `tools/bounded_parallel.rs`; native block-diagonal synthetic control, `MemAvailable`/CPU host reporting, scaling summary, work-note classification and report/stdout shape. Under deterministic stub `rustc`/tool fixtures the report matches Python byte-for-byte after normalising live `host.available_memory_mb`/`host.cpu_count`, stdout matches after the temporary out path, and missing-`rustc` rc=1 refusal is covered. No real benchmark is run. |
| `tools/acceleration_policy.py` | `src/tools/acceleration_policy.rs` + `src/bin/acceleration_policy.rs`, using `instruction_sim_core.rs` | Sealed-safe policy validator, provenance/contamination text checks, entry/manifest/isolation/environment checkers, and isolated cached-vs-uncached firing control over the two committed ELF fixtures. `validate`, 15 `check-entry`/`check-isolation`/`check-env`/`check-manifest` acceptance/attack/refusal cases and `firing-control` report/stdout match Python byte-for-byte (including rc=3 policy refusals and tampered-manifest refusal). Full `instruction_sim_cache.py`/`lemma_cache.py` remain pending with their own entries. |
| `tools/attempt_budget.py` | `src/tools/attempt_budget.rs` + `src/bin/attempt_budget.rs`, using native `attempt_ledger.rs` | Positive-integer attempt-budget protocol validation, preregistration budget extraction, ledger budget/exhaustion/failure-information validation and deterministic attempt-table generation/check. `validate-protocol`, 8 preregistration cases, 16 ledger acceptance/refusal cases (overspend, budget increase/mismatch, exhausted-before-limit, missing transcript/failure information, target mismatch, unlimited budget) match Python stdout/stderr/rc byte-for-byte; `table --check` matches recorded stdout and `table --write` into temp files reproduces the committed JSON and Markdown byte-for-byte. |

Shared boundary: all paths remain argument/root-confined; tests operate on
temporary files/copies; no sealed evidence, real spend/void, proof build, real
benchmark, network or protected path is touched by the Rust binaries or tests.
No Python runtime dependency is added.

## 3. Remaining blockers and next step

`research/rust-port-inventory.json` still reports `pending=219`, `ported=103`;
within `T11.131.7`, `pending=97`, `ported=24`
(`inventory_status_counts.txt`). The immediate next `T11.131.7` named-batch
blockers remain recorded in `research/rust-port-inventory.overrides.json`:

- Cache dependency pair: `tools/instruction_sim_cache.py` (full task-local
  instruction-effect/prefix-simulation cache, serialization and self-test;
  `instruction_sim_core.rs` is only the native firing-control subset) and
  `tools/lemma_cache.py` (content-addressed lemma cache identity/recheck graph).
  Next step: port cache entry schemas, serialization and refusal fixtures over
  committed `.o`/lemma fixtures.
- Arithmetic/reference: `tools/engine_prediction.py`,
  `tools/concrete_counterexample.py`, `tools/math_state_snapshot.py`.
- Evidence/report/ledger: `tools/current_evidence.py`,
  `tools/pending_repair_ledger.py`, `tools/sealed_report.py`, plus the remaining
  `dev/` prototypes. No parity is claimed for any pending file.

## 4. Literature consulted

External documentation was fetched on 2026-12-20 with bounded reads
(`curl -L --max-time 8..10`) and stored as compact URL/status/bytes/SHA-256
records in `literature_fetch.txt` (source pages were not copied into the
repository). All eight requests returned `http=200`:

- Barrett reduction — <https://en.wikipedia.org/wiki/Barrett_reduction>
  (`sha256=f2f4fe39e15c9c1779f1e65c5ee9995a828a3ee4aaf40945cddf70424b040d24`)
- Montgomery modular multiplication —
  <https://en.wikipedia.org/wiki/Montgomery_modular_multiplication>
  (`sha256=bb37d720fd91368e09847f97178bf081d0c96c8396a04a0167272d615a966243`)
- Farkas' lemma — <https://en.wikipedia.org/wiki/Farkas%27_lemma>
  (`sha256=3138d4dd48dff134b2888ccbdaa5eef82cce021f33055112304dfabff6635a59`)
- Simplex algorithm — <https://en.wikipedia.org/wiki/Simplex_algorithm>
  (`sha256=3d82ed65f7a694a70a8b3a3d42b3992f77bc575161d27898f1c3b1ebd512a4f4`)
- Karatsuba algorithm — <https://en.wikipedia.org/wiki/Karatsuba_algorithm>
  (`sha256=f68a3e702e09da4c745eff40591957c3aad46f843bae5b54f95b6567100a191f`)
- Multiplication algorithm —
  <https://en.wikipedia.org/wiki/Multiplication_algorithm>
  (`sha256=7cf7261d369729aa089befff36b80e5707cff23eb8bda09750ebfb11998ae435`)
- Arbitrary-precision arithmetic —
  <https://en.wikipedia.org/wiki/Arbitrary-precision_arithmetic>
  (`sha256=c2fefbe0d14af21e057482ec9cc06d9f9230bca5716c288fed8e5eba712fb396`)
- Benchmark (computing) — <https://en.wikipedia.org/wiki/Benchmark_(computing)>
  (`sha256=cd84178e6ab4064526fc32522f292534e611ffb34950cf5493c5287ea15a04b8`)

These references informed the algorithm/method framing (exact modular reduction
families, Karatsuba/product schedules, rational simplex/Farkas certificates,
exact rational arithmetic and bounded benchmark methodology); no external code
was copied and parity is against the local Python prototypes and committed
fixtures only.

## 5. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          55          62           0           9          70
Swap:            125         115           9
```

Build (`cargo_build_bins.txt`; 70 G available satisfies the 3× rule for the
8 G cap, and every build/test ran under `tools/cap.sh --timeout 900 8G`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bins
warning: `tekmerion` (lib) generated 87 warnings (run `cargo fix --lib -p tekmerion` to apply 42 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=3245532 rc=0 sampled_group_peak_rss_kb=31248 max_process_vmhwm_kb=31248 elapsed_s=0.242
rc=0
```

### Inventory

`port_inventory_write_check.txt`:

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=411905 markdown_bytes=51008
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
write_rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=411905 markdown_bytes=51008
check_rc=0
```

### Tests

New focused tests (`cargo_test_new.txt`), under the 8 G cap with low-memory
test profile settings:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7c_arithmetic_lattice_policy_tools
cargo_test_rc=0
cap.sh: preflight memory available_gb=69 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
     Running tests/t11_131_7c_arithmetic_lattice_policy_tools.rs (target/debug/deps/t11_131_7c_arithmetic_lattice_policy_tools-f9f1ddff74bad5a5)
running 9 tests
test fixtures_are_compact_and_contain_no_python ... ok
test attempt_budget_parity_and_refusals ... ok
test acceleration_policy_parity_and_refusals ... ok
test linear_bound_cert_parity_and_refusals ... ok
test bounded_parallel_bench_stub_parity_and_refusals ... ok
test sparse_linear_bench_stub_parity_and_refusals ... ok
test tiered_exact_arith_bench_stub_parity_and_refusals ... ok
test product_lattice_recognize_parity_and_check ... ok
test modular_arith_parity_and_refusals ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.82s
cap.sh: group=3247323 rc=0 sampled_group_peak_rss_kb=53920 max_process_vmhwm_kb=31364 elapsed_s=0.862
```

Existing relevant tests (`cargo_test_existing_relevant.txt`), with the same
memory profile and cap:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_0_1_inventory_foundation --test t11_131_7a_arithmetic_experiment_tools --test t11_131_7b_report_benchmark_tools
cargo_test_rc=0
cap.sh: preflight memory available_gb=69 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
     Running tests/t11_131_0_1_inventory_foundation.rs (...)
running 1 test
test t11_131_0_inventory_cli_write_and_fail_closed ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_131_7a_arithmetic_experiment_tools.rs (...)
running 9 tests
... (9 passed; 0 failed)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.11s
     Running tests/t11_131_7b_report_benchmark_tools.rs (...)
running 5 tests
... (5 passed; 0 failed)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
cap.sh: group=3248589 rc=0 sampled_group_peak_rss_kb=49972 max_process_vmhwm_kb=30592 elapsed_s=3.486
```

Resource note: an overlapping second capped invocation launched in parallel was
refused by the heavy-session lock (`rc=75`, `heavy-session lock busy`) and was
re-run sequentially (the rc=0 run recorded above). All subsequent builds/tests
were run one heavy process at a time.

### Parity demos

`parity_demos.txt` records actual native-binary commands, outputs, exit codes
and SHA-256 digests on read-only fixtures and temporary outputs. Selected actual
lines:

- `modular_arith --check`: rc=0, 62 B stdout, SHA-256
  `ca7e4022f074075c24e02d93bb3cbf531b9c9119a4407e1d1342449014758ea2`;
  `run` compact fixture rc=0, 29,503 B report with `cmp_expected_run_report_rc=0`;
  `verify` rc=0, 121 B, SHA-256
  `470bd89144f6ff24b9bd1ed1e2432d7111e8388db8158c0ff0fa9e880ec2188d`;
  `identify` rc=0 1,355 B; `execute` ok rc=0 1,039 B; refused rc=3 138 B;
  malformed JSON rc=1 with `MalformedJson`; `.ml` path guard rc=1 with
  `ForbiddenInputPath`.
- `product_lattice --check`: rc=0, 222 B stdout, SHA-256
  `c356a1f38fc82f5f08609d912e1dee079ef1cd868674cc6ba09fe34ecf3ebd3d`;
  `recognize schoolbook_arm_n3.S` rc=0, 4,986 B with
  `cmp_schoolbook_arm_n3_stdout_rc=0`; `unaligned_load.S` refusal rc=1, 283 B,
  SHA-256 `a6e34cf1e4fdcfbbf3701a44661a14254c0d512c44c24cc4bb51f4d30352e4ef`.
- `linear_bound_cert --check`: rc=0, 71 B stdout; `run` compact fixture rc=0,
  13,659 B with `cmp_expected_run_report_rc=0`; `solve` rc=0 178 B
  (`digest=c4289241620943bf59e021d0faa1ff7ccedba41c26df0a00cab67201104732b3`);
  `verify` rc=0 198 B; `native` rc=0 271 B; infeasible refusal rc=1 185 B.
- `tiered_exact_arith_bench` deterministic stub run rc=0, stdout 3,504 B,
  `cmp_tiered_report_rc=0`; `sparse_linear_bench` stub run rc=0, stdout 53 B,
  `cmp_sparse_report_rc=0`; `bounded_parallel_bench` stub run rc=0, stdout
  1,143 B, `cmp_bounded_host_normalised_report_rc=0` (raw host lines
  `available_memory_mb=71939`, `cpu_count=16`).
- `acceleration_policy validate` rc=0, 733 B with `cmp_validate_stdout_rc=0`;
  `check-entry` ok rc=0 265 B; prohibited tag rc=3 106 B stderr
  (`prohibited-theorem-name MONT_PIN`); `check-isolation` ok rc=0 98 B;
  `check-manifest` arm rc=0 307 B; `firing-control` rc=0 100 B stdout with
  `cmp_firing_report_rc=0`.
- `attempt_budget table --check` rc=0, 164 B with
  `cmp_table_check_stdout_rc=0`; `validate-protocol` rc=0 309 B;
  `validate-preregistration` targets rc=0 77 B and unlimited refusal rc=1
  102 B; `check-ledger` ok rc=0 96 B and overspend refusal rc=1 635 B.

### Fixtures, protected paths, git and lint

`fixture_sizes_and_sha256.txt`: `files=286`, `total_bytes=221684`,
`max_bytes=35996`, `limit_bytes=8388608`, `over_limit=0`, `python_files=0`.

`baseline_and_protected_paths.txt`: `proof-consultations.jsonl` 0 lines;
protected git status output empty; `git rev-parse --short HEAD` is `75a19415`;
`git status --short` lists only the intended tracked modifications and new
Rust source, test, fixture and measurement paths.

`git_diff_stat.txt` records the actual tracked `git diff --stat` output:
7 files changed, 307 insertions(+), 85 deletions(-) (new Rust source, tests,
fixtures and receipt/measurements are new files in the working tree).

`python_receipt_lint.txt` records `python3 tools/receipt_lint.py` output and
exit code (run after this receipt was written).
