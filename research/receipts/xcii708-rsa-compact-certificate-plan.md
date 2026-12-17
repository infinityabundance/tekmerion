# XCII.708 — RSA-sized width compact-certificate plan and compiler bloat control (T11.112.9)

- **Task:** T11.112.9 (P2), structural certificate for RSA-sized widths and
  compiler bloat control.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Base commit:** `f195d7dd704cc2392b387524f6a7336e8c652c32` (short `f195d7dd`).
- **Outcome in one line:** an honest scaling record (XCII.695 measured slope
  2.828396 and rising local exponent 3.904718 at 8→9; fixed extrapolation
  explicitly labelled hypothetical/unmeasured with no RSA memory claim;
  XCII.706 preloaded image removes helper-load wall time only, 643.404→47.366 s
  with peak RSS 40,236→40,068 kB) is paired with a typed sparse per-limb
  `compact_certificate.rs` prototype/checker (10 unit tests; concrete synthetic
  widths 4..9, structural certificate data 10..16; streaming checker retains one
  boundary and zero derived theorems; canonical serialization/size accounting;
  typed missing/overbroad/carry/weight/modulus/order refusals) and a concrete
  `tools/arith_boundary.py --check` audit freezing `emit.rs` opaque proof-string
  blocks at 78 blocks / 367,828 B (decision 0006); release rebuild/refreeze/
  artifacts/baseline `316f7887…`/249,701 B/30-30 diff=0/279-row identity-only
  census were refreshed per XCII.702. No coverage, kernel-proof or RSA memory
  claim is made.

No human proof or locked path was opened. Proof tree remained mode `0000` and
`research/axis-a/proof-consultations.jsonl` remained 0 lines. Scratch lives
under git-ignored `.bench/xcii708/**`.

## 0. Resource record and limits

`free -g`, `df -h .` and `sh tools/mem_guard.sh --cap 6G` before the heavy runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          71           0          15          87
Swap:            125          29          95
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=87 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=29 chosen_gb=6 verdict=allow reason=ok
```

Every cargo/build/test/census/freeze command ran through `tools/cap.sh` or
`tools/cap_cargo.sh` with a 6G cap, one heavy process at a time, with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii708/sessions.jsonl`.
No cap fired. The ledger has 34 sessions and `nonzero_rc=3`; the three nonzero
entries are short development-stage failures (focused test assertion rc=101
2.0 s of test work; a borrow-checker compile error rc=101; the first clippy
lifetime lint rc=101), all corrected and re-run green (the failing sessions
recorded 61.738 s, 3.726 s and 5.135 s wall time). No HOL proof, kernel run or
human proof access was performed; disk stayed above 3 GB free.

## 1. Files changed / new

| path | change / sha256 |
|---|---|
| `src/tools/arith_derive/compact_certificate.rs` | new typed sparse per-limb compact-certificate module + 10 tests, 77,327 B, `sha256 76445d71b2ca70114c42f8eac302daf4c06ed8b233fe8c57d16ce55054e10821` |
| `src/tools/arith_derive/mod.rs` | modified: declare and export compact-certificate interface, 21,871 B, `sha256 9f0fdd5376a1b01ca9cd1f5899fe6d13cf9f774e4f4dfd3a525500611f16a6ef` |
| `examples/xcii708_compact_certificate.rs` | new deterministic structural report example, 4,509 B, `sha256 c04ebb400d12bdd7caf08ea011d31ed20d2c85ba415b46acd2512de45ff4c4c1` |
| `tools/arith_boundary.py` | new deterministic boundary audit, 22,168 B, `sha256 c591c96b0ad322302a454cfe874e85fccb7f3eaf277da240efc063753a2e3e22` |
| `tools/arith_boundary_baseline.json` | new measured baseline allowlist, 13,646 B, `sha256 182437eb2acdd130fcff02357a8731d3cae54af46d58d6c402e4e250fa68db09` |
| `tests/test_arith_boundary.py` | new 6 fixture-based boundary tests, 6,710 B, `sha256 514a883c3adcd4f8c7fe5e935f879bdcc5d4ef12f6b514c789b54bbc4fe77805` |
| `tests/test_xcii708_report.py` | new 6 report tests, 4,853 B, `sha256 064eba337cf4d3c95c871b989aa3b4673a60d5ec15ecb2165e680f4382969ccf` |
| `research/decisions/0006-compact-certificates-and-module-boundary.md` | new decision record, 7,180 B, `sha256 8f6987f4d37fb9d8b113dde105d0849434b4abac5ebffb586b2b0cad0f9fa4e1` |
| `research/experiments/xcii708/README.md` | new experiment guide, 2,044 B, `sha256 40d8b2838922dce9b6e4e53ac75c864f0f86d8fe7c6b43be3038afda82595880` |
| `research/experiments/xcii708/report.py` | new deterministic report generator/checker, 21,311 B, `sha256 2753f1788d38dcbaa279482c5e55ff16963ae841347935167ffd3f7a26f353e8` |
| `research/experiments/xcii708/report.json` | new deterministic report, 19,633 B, `sha256 8a45877d23dafbecac88ae7088d4c132d8074221ba6d3556708f222b5cefd9d3` |
| `research/experiments/xcii708/report.md` | new deterministic report, 6,253 B, `sha256 f3fd2cfdffbe52fe373874b2911e0d7a5794bb27c39ad4c4cc4734c839c230a3` |
| `research/experiments/xcii708/prototype-report.txt` | new deterministic prototype output, 5,057 B, `sha256 f8f092f338b75d9fc330a34b46b0d8256ef22bd17b7447bd9f33d06c8589eaa0` |
| `research/receipts/xcii708-rsa-compact-certificate-plan.md` | this receipt |
| `research/sealed/frozen.json` | refreshed engine digests/sizes, 5,663 B, `sha256 f9c712e0a440bf56d8a4a87500eaf13dcdd5647be4c3d6ecd16a070acd2a83a6` |
| `research/sealed/artifacts/sha256/f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946.xz` | new additive release `emit` artifact, 1,772,116 B |
| `research/sealed/artifacts/sha256/e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3.xz` | new additive release `emit_x86` artifact, 1,800,020 B |
| `research/axis-a/current-emission.csv` | identity-only 279-row census refresh, 208,404 B, `sha256 5d38ed586f001807522c14a184150d87da270d1c8f236b984086b97154d6a39d` |
| `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md` | derived dashboard/claims refresh, `sha256 96cd83ec…`, `3168b62d…`, `f46f91a3…` |
| `TODO.md` | T11.112.9 marked done with note; no other item edited, `sha256 43d146be40858ad596d655ab467fe0faa8142fd1657f8ed3c827ce7c511d1412` |

No coverage/ledger counts, proof files, historical receipts or unrelated
`emit.rs` lines were modified (`src/tools/emit.rs` bytes/lines are identical to
the baseline).

## 2. Deliverable 1 — honest scaling record (no invented RSA numbers)

`research/experiments/xcii708/report.py` reads the committed XCII.695
`scaling.json` and the XCII.706 timing table and derives every number; no
number is hand-typed. Measured values (widths 4..9 only): peak RSS 330,388 /
513,564 / 832,748 / 1,325,380 / 2,067,204 / 3,274,308 kB; empirical log-log
slope 2.828396 (R² 0.986621); consecutive local exponents 1.976785, 2.651121,
3.014735, 3.328788, 3.904718 (width 8→9). The report explains that a fixed
extrapolation is arithmetic from an empirical fit, not a measurement: the local
exponent itself rises, only one closed run exists per width, the peak is a 0.5 s
sample, width 9 used a 6G cap vs 3G for 4..8, and the family is synthetic. The
illustrative ratios in the report (widths 10, 12, 16 relative to 9, using the
fitted slope vs the 8→9 local exponent: 1.347163/1.508933, 2.256193/3.075038,
5.090406/9.455861) are explicitly labelled
`hypothetical_unmeasured_not_a_memory_prediction`; the report records
`rsa_memory_claim = null` (`not made; no measured RSA memory data exists`).

Preloaded image (XCII.706, one width-4 capture): elapsed 643.404 s → 47.366 s
(ratio 13.583668, 596.038 s saved), peak RSS 40,236 kB → 40,068 kB (difference
−168 kB). The report records this as **removing helper-module load wall time
only**, not a proof-memory reduction; no fake claim is derived from it.

Verbatim report check:

```console
$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
```

## 3. Deliverable 2 — compact per-limb certificate design and prototype

New `src/tools/arith_derive/compact_certificate.rs` (77,327 B) defines:

- `LimbBoundary` carrying `limb_index`, `weight_index`, `word`, `carry`,
  `carry_bound`, `LimbModulusRelation { modulus, inverse, base_bits }` and
  typed `LimbSideCondition` set (`WordBelowBase`, `CarryWithinBound`,
  `WeightWithinWidth`, `ModulusOdd`, `InverseIdentity`).
- `LocalLimbStep` (one independently checkable limb obligation with
  `LimbLocalOperation { left, right }` and exact relation
  `word_before + left*right + carry_before = word_after + 2^64 * carry_after`).
- `LocalLinkObligation` (explicit adjacent link carrying shared weight, carry,
  carry bound, modulus and inverse).
- `CompactCertificate`, deterministic canonical text serialization
  (`to_canonical_text`/`from_canonical_text`/`check_serialized`) and
  `CertificateSizeAccounting` (bytes/lines/header/local-step/link/boundary
  counts; not RAM). `SparseCheckFootprint` reports live boundaries/obligations
  and `retained_derived_theorems: 0`.
- Streaming `LimbChainChecker` (at most one boundary, one step, one link) and
  `check_certificate`; typed refusals include `MissingLink`, `OverbroadLink`,
  `OverbroadLocalStep`, `OverbroadSideCondition`, `CarryMismatch`,
  `WeightMismatch`, `ModulusRelationMismatch`, `BoundaryWordMismatch`,
  `LocalEquationMismatch`, `StepLimbMismatch`, `SideConditionFailed`,
  `SerializationMalformed`, `SerializationMismatch`, order/duplicate refusals.
- `build_synthetic_certificate(width)` uses the XCII.695 synthetic family
  `2^32 + 2n + 1`; widths 4..9 are concrete synthetic modulus/steps, widths
  10..16 exercise certificate data only. This is a structural/prototype check,
  **not** a HOL Light kernel proof and **not** measured RSA memory.

Focused Rust tests (10 passed, capped 6G; earlier two corrected development
runs are the ledger's rc=101 sessions):

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --lib compact_certificate -- --nocapture
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=87 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized] target(s) in 55.58s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-38b5a501613dd75e)

running 10 tests
test tools::arith_derive::compact_certificate::tests::boundary_word_and_side_conditions_are_checked ... ok
test tools::arith_derive::compact_certificate::tests::carry_mismatch_is_refused ... ok
test tools::arith_derive::compact_certificate::tests::missing_link_is_refused ... ok
test tools::arith_derive::compact_certificate::tests::modulus_relation_mismatch_is_refused ... ok
test tools::arith_derive::compact_certificate::tests::overbroad_link_is_refused ... ok
test tools::arith_derive::compact_certificate::tests::serialization_detects_tamper_and_is_deterministic ... ok
test tools::arith_derive::compact_certificate::tests::sparse_checker_retains_one_boundary_and_no_theorem_list ... ok
test tools::arith_derive::compact_certificate::tests::structural_certificate_data_exercises_widths_10_to_16 ... ok
test tools::arith_derive::compact_certificate::tests::synthetic_certificates_check_for_widths_4_to_9 ... ok
test tools::arith_derive::compact_certificate::tests::weight_mismatch_is_refused ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1103 filtered out; finished in 0.00s

cap.sh: group=1192201 rc=0 sampled_group_peak_rss_kb=2823940 max_process_vmhwm_kb=2897992 elapsed_s=55.605
```

Prototype report (`research/experiments/xcii708/prototype-report.txt`, produced
by `cargo run --offline --example xcii708_compact_certificate`, capped 6G):

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo run --offline --example xcii708_compact_certificate
...
COMPACT_CERTIFICATE_PROTOTYPE_V1
scope=structural_synthetic_certificate_data_not_kernel_proof_not_measured_rsa_memory
width=4 modulus=4294967305 inverse=1594163068045332025 chains=4 local_steps=16 links=12 serialized_bytes=5391 serialized_lines=36 header_bytes=145 local_step_bytes=3542 link_bytes=1704 boundary_records=32 unique_boundary_records=20 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=5 modulus=4294967307 inverse=15550147896810572707 chains=5 local_steps=25 links=20 serialized_bytes=8549 serialized_lines=53 header_bytes=146 local_step_bytes=5543 link_bytes=2860 boundary_records=50 unique_boundary_records=30 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=6 modulus=4294967309 inverse=6003378248814972613 chains=6 local_steps=36 links=30 serialized_bytes=12389 serialized_lines=74 header_bytes=145 local_step_bytes=7984 link_bytes=4260 boundary_records=72 unique_boundary_records=42 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=7 modulus=4294967311 inverse=7460683158681218799 chains=7 local_steps=49 links=42 serialized_bytes=16989 serialized_lines=99 header_bytes=145 local_step_bytes=10880 link_bytes=5964 boundary_records=98 unique_boundary_records=56 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=8 modulus=4294967313 inverse=7659547712252080369 chains=8 local_steps=64 links=56 serialized_bytes=22333 serialized_lines=128 header_bytes=145 local_step_bytes=14236 link_bytes=7952 boundary_records=128 unique_boundary_records=72 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=9 modulus=4294967315 inverse=9555515628197759515 chains=9 local_steps=81 links=72 serialized_bytes=28411 serialized_lines=161 header_bytes=145 local_step_bytes=18042 link_bytes=10224 boundary_records=162 unique_boundary_records=90 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=10 modulus=4294967317 inverse=2426102395172015933 chains=10 local_steps=100 links=90 serialized_bytes=35342 serialized_lines=198 header_bytes=148 local_step_bytes=22414 link_bytes=12780 boundary_records=200 unique_boundary_records=110 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=11 modulus=4294967319 inverse=11298194857991681959 chains=11 local_steps=121 links=110 serialized_bytes=43119 serialized_lines=239 header_bytes=150 local_step_bytes=27207 link_bytes=15762 boundary_records=242 unique_boundary_records=132 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=12 modulus=4294967321 inverse=6080046846687796265 chains=12 local_steps=144 links=132 serialized_bytes=51435 serialized_lines=284 header_bytes=149 local_step_bytes=32460 link_bytes=18826 boundary_records=288 unique_boundary_records=156 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=13 modulus=4294967323 inverse=10653057963000584723 chains=13 local_steps=169 links=156 serialized_bytes=60773 serialized_lines=333 header_bytes=150 local_step_bytes=38175 link_bytes=22448 boundary_records=338 unique_boundary_records=182 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=14 modulus=4294967325 inverse=17613240774297829941 chains=14 local_steps=196 links=182 serialized_bytes=70734 serialized_lines=386 header_bytes=150 local_step_bytes=44352 link_bytes=26232 boundary_records=392 unique_boundary_records=210 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=15 modulus=4294967327 inverse=2533787947685084127 chains=15 local_steps=225 links=210 serialized_bytes=81242 serialized_lines=443 header_bytes=149 local_step_bytes=50993 link_bytes=30100 boundary_records=450 unique_boundary_records=240 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
width=16 modulus=4294967329 inverse=6572393664458228705 chains=16 local_steps=256 links=240 serialized_bytes=92687 serialized_lines=504 header_bytes=149 local_step_bytes=58096 link_bytes=34442 boundary_records=512 unique_boundary_records=272 max_live_boundaries=1 max_live_local_steps=1 max_live_links=1 retained_derived_theorems=0 checked=yes
summary_widths_4_9 local_steps=271 links=232
refusal_missing_link=chain 0: missing link 1->2
refusal_overbroad_link=chain 0: overbroad link 0->3 (must connect adjacent limbs)
refusal_carry_mismatch=chain 0 limb 0: carry shared_carry mismatch expected=1 found=2
refusal_weight_mismatch=chain 0 limb 1: weight mismatch expected=1 found=2
refusal_modulus_mismatch=chain 0 limb 1: modulus relation modulus mismatch expected=4294967305 found=4294967307
refusal_step_order=local step order is not canonical at index 1
cap.sh: group=1193792 rc=0 sampled_group_peak_rss_kb=2572212 max_process_vmhwm_kb=2573256 elapsed_s=7.884
```

No kernel proof was run for these certificates; widths 10..16 are structural
certificate data only and no memory prediction is made.

## 4. Deliverable 3 — arithmetic boundary audit and decision 0006

`tools/arith_boundary.py` deterministically scans Rust string literals (skipping
comments/char literals), reports line/byte/raw-string/proof-string metrics for
`src/tools/emit.rs` and the 8 dedicated typed modules, and enforces the policy in
`research/decisions/0006-compact-certificates-and-module-boundary.md` using the
recorded baseline `tools/arith_boundary_baseline.json` (`measured_at_base_commit:
f195d7dd…`). An opaque proof-string block is a raw literal ≥ 1,024 bytes
containing any of `prove`, `REWRITE_TAC`, `MESON_TAC`, `CONV_TAC`, `TAUT`,
`SUBGOAL_THEN`, `MATCH_MP_TAC`, `ARITH_TAC`. Refusals cover new/edited opaque
`emit.rs` blocks, block count/byte growth, new `emit.rs` `macro_rules!`, foreign
`.ml`/`.tactic`/`.proof` includes in `emit.rs`, missing typed modules and
unregistered `arith_derive` modules. Line/byte deltas are reported without a
brittle absolute ceiling.

Verbatim audit output:

```console
$ python3 tools/arith_boundary.py --check
arith_boundary: emit.rs lines=43797 bytes=1991057 raw_string_blocks=205 raw_string_bytes=427071 proof_string_blocks=78 proof_string_bytes=367828 macro_rules=0 foreign_proof_includes=0
arith_boundary: dedicated_modules count=8/8 lines=13778 bytes=543099 proof_string_blocks=6 proof_string_bytes=10047
arith_boundary: module=src/tools/arith_derive/mont_unguarded_primitives.rs lines=2535 bytes=116452 raw_string_blocks=74 proof_string_blocks=2 proof_string_bytes=2394 pub_const_str=76 macro_rules=74
arith_boundary: module=src/tools/arith_derive/carry_graph.rs lines=2729 bytes=99844 raw_string_blocks=0 proof_string_blocks=0 proof_string_bytes=0 pub_const_str=0 macro_rules=0
arith_boundary: module=src/tools/arith_derive/compact_certificate.rs lines=2061 bytes=77327 raw_string_blocks=0 proof_string_blocks=0 proof_string_bytes=0 pub_const_str=1 macro_rules=0
arith_boundary: module=src/tools/arith_derive/cmadd_primitives.rs lines=683 bytes=28876 raw_string_blocks=23 proof_string_blocks=1 proof_string_bytes=1249 pub_const_str=22 macro_rules=23
arith_boundary: module=src/tools/arith_derive/state_transition.rs lines=1794 bytes=65942 raw_string_blocks=0 proof_string_blocks=0 proof_string_bytes=0 pub_const_str=0 macro_rules=0
arith_boundary: module=src/tools/arith_derive/pass_close_primitives.rs lines=583 bytes=24932 raw_string_blocks=14 proof_string_blocks=3 proof_string_bytes=6404 pub_const_str=14 macro_rules=14
arith_boundary: module=src/tools/arith_derive/linear_certificate.rs lines=2945 bytes=111619 raw_string_blocks=0 proof_string_blocks=0 proof_string_bytes=0 pub_const_str=0 macro_rules=0
arith_boundary: module=src/tools/arith_derive/check.rs lines=448 bytes=18107 raw_string_blocks=0 proof_string_blocks=0 proof_string_bytes=0 pub_const_str=0 macro_rules=0
arith_boundary: arith_derive_all files=58 lines=80039 bytes=3170224 proof_string_blocks=8 proof_string_bytes=29005
arith_boundary: baseline proof_string_blocks=78 proof_string_bytes=367828 emit_lines=43797 emit_bytes=1991057 delta_lines=0 delta_bytes=0
arith_boundary: refusals=0
arith_boundary: check=ok
```

Fixture-based tests (6 passed) exercise clean pass/JSON determinism, new and
edited opaque proof blocks, `macro_rules!`/foreign include growth, unregistered
and missing typed modules, and the real repository check:

```console
$ python3 -m unittest tests.test_arith_boundary -v
test_clean_fixture_passes_and_json_is_deterministic ... ok
test_edited_opaque_proof_block_is_refused ... ok
test_macro_rules_and_foreign_proof_include_are_refused ... ok
test_new_opaque_proof_block_is_refused ... ok
test_repository_check_passes ... ok
test_unregistered_and_missing_typed_modules_are_refused ... ok
----------------------------------------------------------------------
Ran 6 tests in 0.558s
OK
```

Report tests (`tests.test_xcii708_report`, 6 passed) check report
reproducibility, measured-value agreement with XCII.695, no invented RSA memory
claim, wall-time-only preloaded interpretation, prototype counts/scope and clean
boundary audit:

```console
$ python3 -m unittest tests.test_xcii708_report -v
test_boundary_audit_is_clean ... ok
test_measured_scaling_values_match_xcii695 ... ok
test_no_invented_rsa_memory_claim ... ok
test_preloaded_image_is_wall_time_only ... ok
test_prototype_counts_and_scope ... ok
test_report_reproduces_deterministically ... ok
----------------------------------------------------------------------
Ran 6 tests in 0.464s
OK
```

## 5. Refreeze, artifacts, baseline and 30/30 regression

Because `src/**` changed, the XCII.702/707 full discipline was run. Before
rebuild:

```text
609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a  target/release/emit
fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6143208 target/release/emit
6289184 target/release/emit_x86
2392 Cargo.lock
```

Release build (capped 6G, `CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`):

```console
$ ... tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
cap.sh: preflight memory available_gb=87 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 15s
cap.sh: group=1196279 rc=0 sampled_group_peak_rss_kb=3011500 max_process_vmhwm_kb=2322956 elapsed_s=75.351
```

After rebuild:

```text
f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946  target/release/emit
e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6145864 target/release/emit
6291856 target/release/emit_x86
2392 Cargo.lock
```

Deterministic refreeze twice and artifact store/verify:

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii708/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii708/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1200147 rc=0 sampled_group_peak_rss_kb=29536 max_process_vmhwm_kb=37264 elapsed_s=0.068
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii708/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii708/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1200208 rc=0 sampled_group_peak_rss_kb=29424 max_process_vmhwm_kb=37156 elapsed_s=0.069
$ cmp .bench/xcii708/frozen_run1.json .bench/xcii708/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
f9c712e0a440bf56d8a4a87500eaf13dcdd5647be4c3d6ecd16a070acd2a83a6  .bench/xcii708/frozen_run1.json
f9c712e0a440bf56d8a4a87500eaf13dcdd5647be4c3d6ecd16a070acd2a83a6  .bench/xcii708/frozen_run2.json
f9c712e0a440bf56d8a4a87500eaf13dcdd5647be4c3d6ecd16a070acd2a83a6  research/sealed/frozen.json
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946 uncompressed=6145864 stored=1772116 path=research/sealed/artifacts/sha256/f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946.xz
store: emit_x86 digest=e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3 uncompressed=6291856 stored=1800020 path=research/sealed/artifacts/sha256/e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3.xz
store=ok stored=2 total_store_bytes=55901324 budget_bytes=20971520
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946 bytes=6145864 stored=1772116 path=research/sealed/artifacts/sha256/f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946.xz
verify: emit_x86 ok digest=e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3 bytes=6291856 stored=1800020 path=research/sealed/artifacts/sha256/e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline cmadd answer (`316f7887…`, 249,701 B) unchanged:

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii708/baseline_original.answer
...
wrote .bench/xcii708/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii708/baseline_original.answer
249701 .bench/xcii708/baseline_original.answer
```

Debug emitters rebuilt (capped):

```console
$ ... tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 0.11s
cap.sh: group=1200522 rc=0 sampled_group_peak_rss_kb=311184 max_process_vmhwm_kb=156132 elapsed_s=0.131
670c78471b67bd2e88b71c7d9e45a4cf3b988285bb5c1c68f8f8a33375462537  target/debug/emit
97f3dc90585f7331a9986f5c2ec91b3edec5c12cebf6cbe581052ec86b3ad164  target/debug/emit_x86
18767344 target/debug/emit
19164648 target/debug/emit_x86
```

30/30 non-regression `total=30 diff=0` (all rows `MATCH`, including `x86_madd`,
all ARM demont/corpus and 18 x86 corpus lg/adx/sf answers; verbatim log in
`.bench/xcii708/nonreg.log`, summary line):

```text
total=30 diff=0
cap.sh: group=1200643 rc=0 sampled_group_peak_rss_kb=199116 max_process_vmhwm_kb=189756 elapsed_s=5.780
```

279-row census identity-only refresh (before copy
`.bench/xcii708/emission-before.csv`; verbatim census tail and comparison):

```console
$ ... python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
cap.sh: preflight memory available_gb=86 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
wrote research/axis-a/current-emission.csv rows=279
compiler_revision f195d7dd704cc2392b387524f6a7336e8c652c32
emitter_source_sha256 7b1ff4c5d80abb3da39b237f8cd5aea21df29bcd35d9781d890ca73611ecb1b5
...
cap.sh: group=1200919 rc=0 sampled_group_peak_rss_kb=335136 max_process_vmhwm_kb=190408 elapsed_s=240.020
```

```text
before_rows 279
after_rows 279
before_tasks_unique 279
after_tasks_unique 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
task_same=True
emission_path_same=True
emitted_sha256_same=True
audit_sha256_same=True
matches_same=True
command_same=True
unique_after_compiler_revision ['f195d7dd704cc2392b387524f6a7336e8c652c32']
unique_after_emitter_source_sha256 ['7b1ff4c5d80abb3da39b237f8cd5aea21df29bcd35d9781d890ca73611ecb1b5']
unique_after_emitter_sha256 ['670c78471b67bd2e88b71c7d9e45a4cf3b988285bb5c1c68f8f8a33375462537', '97f3dc90585f7331a9986f5c2ec91b3edec5c12cebf6cbe581052ec86b3ad164']
unique_after_emitter_bytes_sha256 ['670c78471b67bd2e88b71c7d9e45a4cf3b988285bb5c1c68f8f8a33375462537', '97f3dc90585f7331a9986f5c2ec91b3edec5c12cebf6cbe581052ec86b3ad164']
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Only identity columns (`compiler_revision`, `emitter_sha256`,
`emitter_bytes_sha256`, `emitter_source_sha256`) changed; emitted/audit digests,
matches counts (yes=233/no=46) and commands stayed identical.

Derived identity checks (all capped or deterministic; rc=0):

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 7b1ff4c5d80abb3da39b237f8cd5aea21df29bcd35d9781d890ca73611ecb1b5
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ python3 .bench/xcii700/refresh_construction_record_hashes.py
updated_records 0
regenerated hand-choices.csv
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (21750 bytes), research/dashboard.json (37969 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

The dashboard/CLAIMS diff is the census identity rows plus the TODO open-item
summary change for marking T11.112.9 complete (open items 1908→1907,
review-intake open 87→86, T11.112 open 1→0); coverage stays 279/898 and
`research/axis-a/coverage.csv` was not modified.

## 6. Validation

Full Rust suite after all changes (single build job/test thread, 6G cap):

```console
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=1208114 rc=0 sampled_group_peak_rss_kb=3545356 max_process_vmhwm_kb=3571844 elapsed_s=170.935
$ python3 -c '... summary ...'
suites 205 passed 2588 failed 0 ignored 9
failed_results 0
```

Clippy (`-D warnings`, 6G cap):

```console
$ ... tools/cap_cargo.sh --timeout 1200 6G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized] target(s) in 0.02s
cap.sh: group=1229755 rc=0 sampled_group_peak_rss_kb=78844 max_process_vmhwm_kb=55012 elapsed_s=0.073
```

Full Python suite (6G cap; 4 pre-existing ResourceWarnings in
`tests/test_answer_version.py` omitted from the quote, full log
`.bench/xcii708/unittest_full.log`):

```console
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 158 tests in 18.039s
OK
cap.sh: group=1229833 rc=0 sampled_group_peak_rss_kb=246180 max_process_vmhwm_kb=234680 elapsed_s=18.097
```

Receipt lint, marginal-cost and proof lock (the marginal-cost check reads HEAD;
after this receipt commits, its measured_receipts/footer counts increase and
`research/axis-a/marginal-cost.{json,md}` are refreshed in a separate derived
output commit):

```console
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=36 measured_kernel_sessions=2283 measured_elapsed_s=98637.398 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/proof_access.py status
  "content_read": false,
  "locked": true,
  "state_manifest_used_for_locked": false
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

`git --no-pager diff --check` reported trailing-whitespace on the 279
`research/axis-a/current-emission.csv` diff lines because that file uses CRLF
line endings in both the old and new versions (the same Python csv writer
behaviour recorded in XCII.702); no other whitespace issue was reported.
Staged blob size check before commit (largest first; all < 8,388,608 B):

```text
1890112 TODO.md
1800020 research/sealed/artifacts/sha256/e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3.xz
1772116 research/sealed/artifacts/sha256/f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946.xz
208404 research/axis-a/current-emission.csv
...
```

## 7. Honesty and limits

- The compact-certificate module is a structural/prototype checker with unit
  tests and deterministic serialization/size accounting; it does not replay HOL
  Light kernel proofs and is not connected to production proof emission yet.
  Widths 10..16 exercise certificate data only; no runtime memory was measured
  for them.
- No RSA memory claim is made. The illustrative extrapolation ratios are
  explicitly hypothetical/unmeasured arithmetic from an empirical fit; XCII.695
  measured widths 4..9 only (one run each, sampled peak, width 9 under a 6G cap).
- XCII.706's preloaded image removes helper-module load wall time only
  (643.404→47.366 s; peak RSS 40,236→40,068 kB in one width-4 capture); it is
  not a proof-memory reduction.
- The boundary audit is a deterministic source-text audit (raw string blocks
  and module registration); it does not measure runtime memory or prove
  mathematical correctness of typed module text.
- `src/tools/emit.rs` was not edited; its baseline 43,797 lines / 1,991,057 B /
  78 opaque proof blocks / 367,828 B is unchanged (`delta_lines=0
  delta_bytes=0`).
- No coverage, synthesis, benchmark or official-evaluator claim is made; no
  coverage/evidence ledger cell or historical receipt was modified. No HF push
  was attempted; commits and pushes are to `staging` and `gitea-ssh`/`bitbucket`
  only.

```console
$ sh tools/receipt_state.sh
base=f195d7dd704cc2392b387524f6a7336e8c652c32 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=34 elapsed_s=765.162 max_session_s=240.020 nonzero_rc=3
<!-- END TEKMERION_HARNESS_SESSIONS -->
