# XCII.710 — constant-time beyond straight-line: loop + secret select, named latency assumption, upstream baseline, event-trace generation (T11.113.2)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `be460413ed05dcb630d7a2df2e6af763000ac0e8` (short `be460413`)
- **Scope:** T11.113.2 review items from XCII.700 — typed loop and secret-dependent
  fixed-latency selection obligations/refusals in
  `src/tools/arith_derive/relational_ct.rs`; named caller-supplied
  latency/hardware assumptions (defeaters) in `LatencyPolicy` and certificate
  rendering; a private loop+select development-corpus routine kernel-checked
  with the approved `uarch_event` prelude; a reproducible public-metadata
  upstream baseline count; and a deterministic event-trace theorem generator
  checked on the existing XCII.697 instance and the new loop instance. Decision
  record `research/decisions/0007-constant-time-latency-and-selection.md`.
  No hardware constant-time claim, coverage row, benchmark admission or
  synthesis claim is made. No human proof or locked path was opened.

## 1. Typed obligations, selection vs branch, loop control, named assumption

`src/tools/arith_derive/relational_ct.rs` (now 99,227 B,
`sha256 48e3e8d8422e5c407ec9fb9225f1d2619f20c7a48813b1a7a3458129e3b7f772`)
adds, backward-compatibly with `LatencyPolicy::new` and existing tests:

- `ConditionalSelectionIndependence` / `LoopControlIndependence` obligation
  classes and variants (`token` values `conditional-selection-independence` and
  `loop-control-independence`).
- Fixed-latency data-selection recognition (`csel`/`csinc`/`csinv`/`csneg`/
  `cinc`/`cinv`/`cneg`/`cset`/`csetm` on ARM; `cmov*`/`set*` on x86)
  distinguished from true conditional control flow (`b.*`/`cbz`/`cbnz`/`tbz`/
  `tbnz`, x86 `j*`/`loop*`). A secret-flag selection is admitted only with an
  explicit `conditional-selection-independence` obligation and fixed-latency
  policy; otherwise it is refused as `SecretDependentFlagPath`. Secret true
  branches, secret indirect control flow and secret flag branches still refuse.
- Loop-branch detection by decoded address (direct branch target <= branch
  address). A loop branch requires `loop-control-independence`; public loop
  counters/flags discharge it; a secret counter/flag refuses as
  `SecretDependentLoopBound`.
- `LatencyAssumption { mnemonic, assumption }` records in `LatencyPolicy`
  (`assumptions`, `required_assumptions`, `with_assumption`,
  `require_assumption`, `assumption_for`, `assumption_records`) with
  `MissingLatencyAssumption` refusal when a required mnemonic lacks its named
  defeater. Certificate rendering includes `latency-policy`, every
  `latency-assumption(<mnemonic>): ... (caller-supplied model assumption, not
  proved from hardware)` and `required-latency-assumptions=[...]`.
  `RelationalCtCertificate` carries `latency_policy`, `latency_assumptions`,
  `latency_required_assumptions`.
- `DischargeBasis` adds `ExplicitConditionalSelection`, `ExplicitLoopControl`,
  `LatencyAssumption`; `RelationalCtRefusal` adds
  `ConflictingLatencyAssumption`, `MissingLatencyAssumption`,
  `SecretDependentLoopBound`.

Tests cover secret `csel` and x86 `cmovne` selection (admitted only with the
explicit obligation), secret branch refusal (existing tests still pass),
public loop branch with public counter accepted, secret loop counter and
secret loop flag refused, missing named latency assumption refused and present
assumption rendered deterministically, and loop+select decoded dev-corpus
certificate/refusals in `tests/relational_ct.rs` (19,732 B,
`sha256 16aa8e42e8b94126e70cf53e95ff0d094f89aa6ecee8a3595942839fdd194d40`).

Focused unit tests (6G cap, ledger `.bench/xcii710/sessions.jsonl`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --lib relational_ct -- --nocapture
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=89 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Blocking waiting for file lock on build directory
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized] target(s) in 1m 06s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-38b5a501613dd75e)

running 13 tests
test tools::arith_derive::relational_ct::tests::branch_on_secret_flag_is_refused_and_public_flag_discharges ... ok
test tools::arith_derive::relational_ct::tests::certificate_is_deterministic_and_renders_discharges ... ok
test tools::arith_derive::relational_ct::tests::empty_obligations_are_refused_and_never_inferred ... ok
test tools::arith_derive::relational_ct::tests::explicit_missing_obligation_is_refused ... ok
test tools::arith_derive::relational_ct::tests::missing_named_latency_assumption_is_refused_and_present_one_renders ... ok
test tools::arith_derive::relational_ct::tests::public_loop_branch_is_admitted_and_secret_loop_bound_is_refused ... ok
test tools::arith_derive::relational_ct::tests::secret_branch_register_and_secret_flag_select_are_refused ... ok
test tools::arith_derive::relational_ct::tests::secret_csel_selection_is_admitted_only_with_explicit_obligation ... ok
test tools::arith_derive::relational_ct::tests::secret_dependent_address_is_refused ... ok
test tools::arith_derive::relational_ct::tests::secret_x86_cmov_selection_is_admitted_only_with_explicit_obligation ... ok
test tools::arith_derive::relational_ct::tests::state_pair_validation_refuses_empty_and_conflicting_fields ... ok
test tools::arith_derive::relational_ct::tests::unclassified_operand_is_missing_relational_semantics ... ok
test tools::arith_derive::relational_ct::tests::variable_latency_and_unclassified_latency_are_refused ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 1104 filtered out; finished in 0.00s

cap.sh: group=1301600 rc=0 sampled_group_peak_rss_kb=3510336 max_process_vmhwm_kb=3579644 elapsed_s=66.583
```

Integration tests (6G cap):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --test relational_ct -- --nocapture
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=92 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized] target(s) in 1m 09s
     Running tests/relational_ct.rs (target/debug/deps/relational_ct-306bb5affd039dea)

running 6 tests
test dev_corpus_component_refuses_missing_explicit_obligation ... ok
test dev_corpus_component_refuses_secret_dependent_address_and_variable_latency ... ok
test functional_correctness_alone_is_refused ... ok
test loop_and_secret_select_dev_corpus_component_certifies ... ok
test loop_and_secret_select_dev_corpus_refuses_missing_and_secret_bounds ... ok
test straight_line_demont_dev_corpus_component_certifies ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1307227 rc=0 sampled_group_peak_rss_kb=3535712 max_process_vmhwm_kb=3577004 elapsed_s=69.966
```

## 2. Concrete loop + secret-dependent selection development instance

New private synthetic dev-corpus routine under `research/dev-corpus/ct-loop/`
(generated deterministically by `gen_loop_select.py`; no production or human
proof text):

- `bignum_loop_select_dev_n4.S` — 3 setup instructions + 8-instruction loop
  body + `ret` (12 static instructions, 0x30 B code); `z[i] =
  min_unsigned(x[2i], x[2i+1])` for four limbs. Public literal loop counter
  `mov x2, #4`, public pointer updates, backward `cbnz x2, .Lloop`; secret
  comparison flags `cmp x5, x6`; fixed-latency `csel x7, x5, x6, lo`; public
  fixed `ldp`/`str` addresses.
- `bignum_loop_select_dev_n4.o` (576 B,
  `sha256 01fd75fe646b7484c29e4fe097dc88863872576405658120a8a43a50b5025783`),
  normalized decoded listing `bignum_loop_select_dev_n4.dis`,
  `query_loop_select_n4.txt`, README.

Decoded listing (verbatim `llvm-objdump -d --no-show-raw-insn` fixture):

```text
Disassembly of section .text:
0000000000000000 <bignum_loop_select_dev_n4>:
       0:      	mov	x2, #0x4                // =4
       4:      	mov	x3, x1
       8:      	mov	x4, x0
       c:      	ldp	x5, x6, [x3]
      10:      	cmp	x5, x6
      14:      	csel	x7, x5, x6, lo
      18:      	str	x7, [x4]
      1c:      	add	x3, x3, #0x10
      20:      	add	x4, x4, #0x8
      24:      	sub	x2, x2, #0x1
      28:      	cbnz	x2, 0xc <bignum_loop_select_dev_n4+0xc>
      2c:      	ret
```

Kernel-checked with the approved `uarch_event` prelude
(`research/experiments/xcii710/run_event_trace.sh`, generated
`loop_select_ct.ml`, cap 6G, one process at a time):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap.sh --timeout 900 6G -- ./.bench/xcii710/run_loop_select/instance_loop_select.exe > .bench/xcii710/loop_select.run.log 2>&1; echo rc=$?; tail -8 .bench/xcii710/loop_select.run.log
rc=0
s35` to `MAYCHANGE [memory :> bytes (z,32)] ,,
MAYCHANGE [NF; ZF; CF; VF] ,,
MAYCHANGE [events] ,,
MAYCHANGE [PC; X2; X3; X4; X5; X6; X7]`
CT_LOOP_SELECT_SAFETY hyps=0 stamp=[1; 2; 3]
CT_LOOP_SELECT_TWO_RUN hyps=0 stamp=[1; 2; 3]
CT_LOOP_SELECT_SAFETY_OK
cap.sh: group=1311542 rc=0 sampled_group_peak_rss_kb=158628 max_process_vmhwm_kb=158628 elapsed_s=30.827
```

## 3. Upstream baseline count and automatic event-trace generation

Method: `research/experiments/xcii710/upstream_baseline.py` reads ONLY the
public `.bench/s2n-bignum-bench/problems.json` `query`, `category` and
`json.theorem_name`/`json.filename` metadata fields; it never opens a proof
file. Counts are defined by explicit regexes in the script. Actual output
(`upstream-baseline.json` also records dataset sha256
`74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4`):

```text
$ python3 research/experiments/xcii710/upstream_baseline.py
upstream_baseline: wrote /mnt/1tb_kingston/Tekmerion/research/experiments/xcii710/upstream-baseline.json
total_problems 2622
arm_x86_ensures 1095
functional_correctness 898
functional_correctness_maychange_events 830
ensures_and_events_all 1022
common_s1_or_s2 11
functional_correctness_both_s1_s2 0
```

Audit of the review's provisional counts: total 2622 matches; `ensures` word
over `arm.*`+`x86.*` is 1095 (matches); `ensures`+`events` over all queries is
1022 (matches); `common.*` queries containing token `s1` or `s2` is 11 (matches
the provisional "11 two-state" count), but that is a lemma-query token count,
not a routine two-state theorem count: functional-correctness queries with both
`s1` and `s2` tokens = **0**, functional-correctness queries with `events` =
830/898 (arm 404 + x86 426; all 830 expose `MAYCHANGE [events]`), unique
functional-correctness theorem names = 486, unique `filename` metadata values =
668. `SOUNDNESS.md` §A3 states that formal HOL Light constant-time proofs exist
alongside functional correctness for all functions currently used by AWS-LC;
that prose is not a count and those separate proofs are not exposed in the
public problem query metadata. No claim that all upstream routines carry
verified two-run event-trace theorems is made.

Generator prototype: `research/experiments/xcii710/gen_event_trace.py` is
deterministic; it takes an instance JSON, emits `define_from_elf`/
`ARM_MK_EXEC_RULE`, states/proves the `ensures` safety spec with `f_events` /
`read events` via `PROVE_SAFETY_SPEC_TAC`, and derives the two-run event-trace
theorem from that safety theorem using the generic `prove_run` helper that
matches the safety theorem's precondition conjuncts against goal assumptions
(works for one or several `nonoverlapping` conjuncts). Verified on XCII.697
(regenerated instance, log `.bench/xcii710/demont_n4.gen.log`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl research/experiments/xcii710/run_event_trace.sh research/experiments/xcii710/instance_demont_n4.json /mnt/1tb_kingston/Tekmerion/.bench/xcii710/run_demont_n4 > .bench/xcii710/demont_n4.gen.log 2>&1; echo rc=$?; tail -12 .bench/xcii710/demont_n4.gen.log; echo ----; tail -5 .bench/xcii697/ct_n4.run.log
rc=0
 MAYCHANGE [memory :> bytes64 (word_add z (word 8))] ,,
 MAYCHANGE [memory :> bytes64 (word_add z (word 16))] ,,
 MAYCHANGE [memory :> bytes64 (word_add z (word 24))])
s0
s25` to `MAYCHANGE [memory :> bytes (z,32)] ,,
MAYCHANGE [NF; ZF; CF; VF] ,,
MAYCHANGE [events] ,,
MAYCHANGE [PC; X2; X3; X4; X5; X7; X8; X6]`
CT_N4_SAFETY hyps=0 stamp=[1; 2; 3]
CT_N4_TWO_RUN hyps=0 stamp=[1; 2; 3]
CT_N4_SAFETY_OK
cap.sh: group=1312315 rc=0 sampled_group_peak_rss_kb=159408 max_process_vmhwm_kb=159952 elapsed_s=31.363
----
MAYCHANGE [PC; X2; X3; X4; X5; X7; X8; X6]`
CT_N4_SAFETY hyps=0 stamp=[1; 2; 3]
CT_N4_TWO_RUN hyps=0 stamp=[1; 2; 3]
CT_N4_SAFETY_OK
cap.sh: group=41031 rc=0 sampled_group_peak_rss_kb=159344 max_process_vmhwm_kb=159344 elapsed_s=31.203
```

Generator/source Python tests (5 passed; the dataset/ML comparison skip in the
full suite is due to the reserve-scope test's in-process proof-open guard; the
standalone commands are run too):

```text
$ python3 -m unittest tests.test_xcii710_event_trace -v
test_demont_n4_instance_generates_same_two_run_template ... ok
test_loop_select_instance_is_deterministic_and_matches_committed ... ok
test_loop_select_sources_match_generator ... ok
test_committed_baseline_matches_measurement_when_dataset_present ... ok
test_fixture_predicates_and_counts ... ok
----------------------------------------------------------------------
Ran 5 tests in 10.448s

OK
$ python3 research/experiments/xcii710/gen_event_trace.py --instance research/experiments/xcii710/instance_loop_select.json --out research/experiments/xcii710/loop_select_ct.ml --check
gen_event_trace: OK research/experiments/xcii710/loop_select_ct.ml sha256=f5279db7edc9cfb5be82cfb9672ee5612793f784d06c91fdba3bea6e23bd3693
$ python3 research/experiments/xcii710/upstream_baseline.py --check
upstream_baseline: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii710/upstream-baseline.json
$ python3 research/dev-corpus/ct-loop/gen_loop_select.py --check
check: bignum_loop_select_dev_n4.S 53d22f1d694fae44854be44ab93b4c54f2bd662493180fb1ac1f03bb047acbd4
check: query_loop_select_n4.txt 2ab4af9bfa25852cf623aedbc8dc925ade8c790c13f53fa0f8589e36cc7c242f
```

## 4. Validation, refreeze and derived outputs

Resource record before heavy runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          31          80           0          13          93
Swap:            125          42          83
$ sh tools/mem_guard.sh --cap 6G
mem_guard: available_gb=93 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=31 chosen_gb=6 verdict=allow reason=ok
```

Every cargo command ran through `tools/cap_cargo.sh --timeout ... 6G -- cargo
...`; heavy Python/HOL commands ran through `tools/cap.sh --timeout ... 6G --`
with ledger `/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl`. No cap
fired. The ledger's `nonzero_rc=4` entries are all corrected development/test
runs, not cap firings: one early focused compile session `rc=101` (a Rust
borrow-checker error, `mnemonic` moved before its format string, corrected and
re-run green), the Python suite run before the generator test's proof-open-guard
skip was added (`rc=1`, then green), and the two full Rust suite runs `rc=101`
whose only remaining failure is the pre-existing `portability_scan` issue
(the first also had the not-yet-refreshed census, green after refresh).

Full Rust suite after the census refresh (6G cap, single job/thread):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast > .bench/xcii710/fulltest.log 2>&1; echo rc=$?; tail -8 .bench/xcii710/fulltest.log
rc=101
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.83s

error: 1 target failed:
    `--test portability_scan`
cap.sh: group=1355519 rc=101 sampled_group_peak_rss_kb=486092 max_process_vmhwm_kb=495832 elapsed_s=58.423
suites 205 passed 2593 failed 1 ignored 9
test repository_executable_files_carry_no_absolute_paths ... FAILED
```

The sole failure is **pre-existing at HEAD** and unrelated to this task's
research changes: `tests/portability_scan.rs` flags `tools/cargo_guard.sh`
(committed by T11.113.1 in `ec7f13ca`) for `/mnt/` absolute paths; it was not
edited here. Evidence the path is already in the base commit:

```text
$ git show HEAD:tools/cargo_guard.sh | grep -n "/mnt/"
6:#   . /mnt/1tb_kingston/Tekmerion/tools/cargo_guard.sh
13:if [ -x /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh ]; then
15:    /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh "$@"
```

The earlier full-suite run before the census refresh also failed
`tests/evidence_lifecycle.rs::regenerated_dimensions_reproduce_the_hand_guided_row`
because `research/axis-a/current-emission.csv` was stale; it passes after the
identity-only census refresh below.

Clippy (6G cap):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap_cargo.sh --timeout 1800 6G -- cargo clippy --offline --all-targets -- -D warnings
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=93 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 19.79s
cap.sh: group=1332479 rc=0 sampled_group_peak_rss_kb=1800192 max_process_vmhwm_kb=1715344 elapsed_s=19.841
```

Python suite (6G cap; 4 pre-existing ResourceWarnings omitted):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 170 tests in 18.374s

OK (skipped=1)
cap.sh: group=1348900 rc=0 sampled_group_peak_rss_kb=181828 max_process_vmhwm_kb=234744 elapsed_s=18.433
```

Release rebuild, deterministic refreeze twice, artifact store/verify (6G cap):

```text
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock   # before
f4a9440064963b21a3a5570abcbb5fdc96fe0315d8a24f24a253f0af822f5946  target/release/emit
e68c2ce6434b799573462509786142899edd2ef8d699ea61ee6de3fb11d08ec3  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6145864 target/release/emit
6291856 target/release/emit_x86
2392 Cargo.lock
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii710/sessions.jsonl tools/cap_cargo.sh --timeout 1800 6G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 1m 21s
cap.sh: group=1336755 rc=0 sampled_group_peak_rss_kb=2916944 max_process_vmhwm_kb=2888420 elapsed_s=81.426
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock   # after
e20f3a8b3824ecf5ad3ea1d53d5dbf475a63d19a3e62c7861652eb65b559971e  target/release/emit
da145059a7c3e02c4231fd33cea234de737a1be6f363e3ec9fa01759272f1411  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6146448 target/release/emit
6292440 target/release/emit_x86
2392 Cargo.lock
$ tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii710/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii710/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1339820 rc=0 sampled_group_peak_rss_kb=23300 max_process_vmhwm_kb=37032 elapsed_s=0.068
$ tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii710/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii710/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1339882 rc=0 sampled_group_peak_rss_kb=29300 max_process_vmhwm_kb=37032 elapsed_s=0.067
byte_identical=yes
efa31b167b9754f52ad11be8c2b722bd93d0d979541395ac58f5cd3dcf0dac19  .bench/xcii710/frozen_run1.json
efa31b167b9754f52ad11be8c2b722bd93d0d979541395ac58f5cd3dcf0dac19  .bench/xcii710/frozen_run2.json
efa31b167b9754f52ad11be8c2b722bd93d0d979541395ac58f5cd3dcf0dac19  research/sealed/frozen.json
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=e20f3a8b3824ecf5ad3ea1d53d5dbf475a63d19a3e62c7861652eb65b559971e uncompressed=6146448 stored=1772692 path=research/sealed/artifacts/sha256/e20f3a8b3824ecf5ad3ea1d53d5dbf475a63d19a3e62c7861652eb65b559971e.xz
store: emit_x86 digest=da145059a7c3e02c4231fd33cea234de737a1be6f363e3ec9fa01759272f1411 uncompressed=6292440 stored=1800220 path=research/sealed/artifacts/sha256/da145059a7c3e02c4231fd33cea234de737a1be6f363e3ec9fa01759272f1411.xz
store=ok stored=2 total_store_bytes=59474236 budget_bytes=20971520
cap.sh: group=1339995 rc=0 sampled_group_peak_rss_kb=144736 max_process_vmhwm_kb=163616 elapsed_s=2.013
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=e20f3a8b3824ecf5ad3ea1d53d5dbf475a63d19a3e62c7861652eb65b559971e bytes=6146448 stored=1772692 path=research/sealed/artifacts/sha256/e20f3a8b3824ecf5ad3ea1d53d5dbf475a63d19a3e62c7861652eb65b559971e.xz
verify: emit_x86 ok digest=da145059a7c3e02c4231fd33cea234de737a1be6f363e3ec9fa01759272f1411 bytes=6292440 stored=1800220 path=research/sealed/artifacts/sha256/da145059a7c3e02c4231fd33cea234de737a1be6f363e3ec9fa01759272f1411.xz
verify=ok artifacts=2 store=research/sealed/artifacts
cap.sh: group=1340076 rc=0 sampled_group_peak_rss_kb=64116 max_process_vmhwm_kb=66080 elapsed_s=1.547
```

Baseline cmadd answer unchanged (`316f7887…`, 249,701 B):

```text
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii710/baseline_original.answer
wrote .bench/xcii710/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=1340158 rc=0 sampled_group_peak_rss_kb=68824 max_process_vmhwm_kb=75204 elapsed_s=0.215
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii710/baseline_original.answer
249701 .bench/xcii710/baseline_original.answer
```

Debug emitters and 30/30 non-regression:

```text
$ tools/cap_cargo.sh --timeout 900 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 13.34s
cap.sh: group=1340219 rc=0 sampled_group_peak_rss_kb=3083304 max_process_vmhwm_kb=3156904 elapsed_s=13.361
c1bbd80631b58266caa3d2006f1b58eb7314bb9b1dfd1d3c07a1e9e64fb8e067  target/debug/emit
d995b5192873948486873f9d5aa46bdc6cfda848ee30126ca5136327576ff7f1  target/debug/emit_x86
18769608 target/debug/emit
19166920 target/debug/emit_x86
$ tools/cap.sh --timeout 900 6G -- python3 .bench/xcii700/nonreg.py
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=1341021 rc=0 sampled_group_peak_rss_kb=197860 max_process_vmhwm_kb=178888 elapsed_s=5.878
```

279-row census identity-only refresh (6G cap; before copy
`.bench/xcii710/emission-before.csv`; verbatim comparison):

```text
$ tools/cap.sh --timeout 1200 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision be460413ed05dcb630d7a2df2e6af763000ac0e8
emitter_source_sha256 3765ac331457a71c447e160b2f6c79100847de5f8cd488c2ea1ee8b94bec045f
cap.sh: group=1334089 rc=0 sampled_group_peak_rss_kb=332888 max_process_vmhwm_kb=187352 elapsed_s=72.159
$ python3 .bench/xcii710/compare_census.py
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
unique_after_compiler_revision ['be460413ed05dcb630d7a2df2e6af763000ac0e8']
unique_after_emitter_source_sha256 ['3765ac331457a71c447e160b2f6c79100847de5f8cd488c2ea1ee8b94bec045f']
unique_after_emitter_sha256 ['56f342864d496d5d93e10e65ea1b6c470e3519c762dd1a74c3559f5983925a88', '941d06549ef7dbf5fd60edd93c51dccb5d9ddd3c9ee115237cae3fab86729efe']
unique_after_emitter_bytes_sha256 ['56f342864d496d5d93e10e65ea1b6c470e3519c762dd1a74c3559f5983925a88', '941d06549ef7dbf5fd60edd93c51dccb5d9ddd3c9ee115237cae3fab86729efe']
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Derived identity checks (all rc=0):

```text
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 3765ac331457a71c447e160b2f6c79100847de5f8cd488c2ea1ee8b94bec045f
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
$ python3 tools/arith_boundary.py --check
arith_boundary: arith_derive_all files=58 lines=80690 bytes=3197197 proof_string_blocks=8 proof_string_bytes=29005
arith_boundary: baseline proof_string_blocks=78 proof_string_bytes=367828 emit_lines=43797 emit_bytes=1991057 delta_lines=0 delta_bytes=0
arith_boundary: refusals=0
arith_boundary: check=ok
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (25341 bytes), research/dashboard.json (43881 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Because `src/tools/arith_derive/relational_ct.rs` changed, the derived
XCII.708 boundary report was refreshed deterministically (only the
`arith_derive_all` lines/bytes moved: `80039 → 80690` lines,
`3170224 → 3197197` bytes; proof-string blocks stayed 8); `report.py --check`
now prints `report: OK`.

## 5. Changed/new files

| path | role / digest |
|---|---|
| `src/tools/arith_derive/relational_ct.rs` | modified typed layer, 99,227 B, `sha256 48e3e8d8422e5c407ec9fb9225f1d2619f20c7a48813b1a7a3458129e3b7f772` |
| `tests/relational_ct.rs` | modified integration tests, 19,732 B, `sha256 16aa8e42e8b94126e70cf53e95ff0d094f89aa6ecee8a3595942839fdd194d40` |
| `research/dev-corpus/ct-loop/gen_loop_select.py` | deterministic routine generator, `sha256 fc5a7c09…` |
| `research/dev-corpus/ct-loop/bignum_loop_select_dev_n4.S` | generated private source, `sha256 53d22f1d…` |
| `research/dev-corpus/ct-loop/bignum_loop_select_dev_n4.o` | assembled object, 576 B, `sha256 01fd75fe…` |
| `research/dev-corpus/ct-loop/bignum_loop_select_dev_n4.dis` | decoded listing, `sha256 f076bd09…` |
| `research/dev-corpus/ct-loop/query_loop_select_n4.txt` | query text, `sha256 2ab4af9b…` |
| `research/dev-corpus/ct-loop/README.md` | dev-corpus note |
| `research/experiments/xcii710/gen_event_trace.py` | deterministic two-run event-trace generator prototype, `sha256 fdc7c8c6…` |
| `research/experiments/xcii710/instance_loop_select.json` | new loop+select instance metadata, `sha256 70945b1a…` |
| `research/experiments/xcii710/instance_demont_n4.json` | XCII.697 instance metadata, `sha256 70b62789…` |
| `research/experiments/xcii710/loop_select_ct.ml` | generated loop+select ML, `sha256 f5279db7…` |
| `research/experiments/xcii710/run_event_trace.sh` | capped generate/compile/run script |
| `research/experiments/xcii710/upstream_baseline.py` | public-metadata baseline measurement script, `sha256 0d03136b…` |
| `research/experiments/xcii710/upstream-baseline.json` | measured baseline record, `sha256 481c02fb…` |
| `research/experiments/xcii710/README.md` | experiment guide |
| `tests/test_xcii710_event_trace.py` | 5 deterministic generator/baseline tests, `sha256 545b59a4…` |
| `research/decisions/0007-constant-time-latency-and-selection.md` | decision record, `sha256 b22431d1…` |
| `research/sealed/frozen.json` | refrozen engine descriptor, `sha256 efa31b16…` |
| `research/sealed/artifacts/sha256/e20f3a8b….xz` | new `emit` artifact, 1,772,692 B |
| `research/sealed/artifacts/sha256/da145059….xz` | new `emit_x86` artifact, 1,800,220 B |
| `research/axis-a/current-emission.csv` | identity-only 279-row census refresh, `sha256 760d40c5…` |
| `research/experiments/xcii708/report.{json,md}` | derived arith-boundary count refresh (`arith_derive_all` lines/bytes) |
| `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md` | derived dashboard refresh |
| `TODO.md` | T11.113.2 marked done with note; no other item edited |

No coverage/ledger counts changed (coverage stays 279/898). No proof file was
read; `research/axis-a/proof-consultations.jsonl` stayed 0 lines.

## 6. Honesty and limits

- The fixed-latency classification (including `mul`/`umulh` and selection
  instructions) is an explicit caller-supplied model assumption (defeater),
  not proved from hardware. The relational layer and the HOL prelude establish
  instruction-sequence/memory-address/event-trace independence under that
  assumption; they do not prove hardware constant time. Microarchitectural
  timing/power/frequency effects remain outside scope, matching
  `SOUNDNESS.md` §A3's residual-risk statement.
- The loop+select development instance is a private synthetic routine with a
  fixed public literal trip count; its kernel-checked theorem does not generalise
  to dynamic loop bounds, and secret-dependent loop bounds remain refused.
- The upstream baseline is a public-metadata query count (method in §3), not a
  count of kernel-checked two-run CT theorems; `SOUNDNESS.md` §A3's prose is
  cited as prose, not converted into a number.
- The event-trace generator is a prototype for the two development instances;
  it is not wired into production emission and makes no claim about routines
  lacking metadata or proofs.
- The full Rust suite has one pre-existing failure at base HEAD in
  `tests/portability_scan.rs` caused by `/mnt/` paths in
  `tools/cargo_guard.sh` from T11.113.1; it was deliberately not modified here
  as an unrelated file. All other 205 suites / 2593 tests passed.
- No benchmark admission, coverage, synthesis or official-evaluator claim is
  made; no historical receipt was edited.

```text
$ sh tools/receipt_state.sh
base=be460413ed05dcb630d7a2df2e6af763000ac0e8 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=36 elapsed_s=674.116 max_session_s=100.081 nonzero_rc=4
<!-- END TEKMERION_HARNESS_SESSIONS -->
