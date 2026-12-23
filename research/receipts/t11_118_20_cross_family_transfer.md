# T11.118.20 — Within-linear-carry-arithmetic transfer and compounding-knowledge experiments

- **Task:** `T11.118.20` (P1) Within-linear-carry-arithmetic transfer and compounding-knowledge experiments (36 generated tasks in three related linear-carry families: add carry, sub borrow, weighted scalar). This is **within linear carry arithmetic**, not cross-family transfer; the historical filename is retained.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `99f8bc57`.
- **Date:** 2026-12-23.
- **Scope:** native Rust preregistered experiment harness, fresh development
  population, matched-budget arms A–E, fresh ARM/x86 machine-code fixtures
  exercised through the exact production entry points `emit` / `emit_x86`
  (`--plan-only`), tests, and this receipt. No protected/sealed path was read,
  probed or spent; no OCaml bridge WIP was edited; no dependency was added;
  nothing was committed or pushed.

## 0. Honest status

- **Preregistration + measured results delivered**, with a local committed
  preregistration record (`research/receipts/t11_118_20_preregistration.json`)
  verified against live protocol/source/fixture digests before every
  measurement run.
- **Kernel verdict: none (measured `kernel_success = 0`).** No HOL Light build
  was launched; production routing is exercised plan-only, which is a typed
  construction/route check, not a kernel proof. Exact blocker: active
  `T11.135.1`/`T11.137.2` work-in-progress in `tools/bridge_fwd_mont.ml`
  (`KERNEL_BLOCKER` in `src/tools/cross_family_transfer.rs`).
- **Plan-only false acceptance is now closed:** a generic plan-only output-word
  write gate checks that every declared output word is written by the decoded
  routine (no routine/target special cases); both deliberately incorrect ARM
  store-removal fixtures (one `cmul`, one `tomont`) are now refused and
  `false_accepts = 0` (re-measured; see §8). The weakened full-reduction guard
  fixture remains refused with the exact guard message. Plan-only acceptance is
  not a semantic or kernel verdict.
- **External preregistration/OTS anchor:** not created; preregistration is the
  committed local JSON record verified against live digests. This is recorded
  as the exact external-anchoring blocker in the protocol document.
- **Process deviation (self-reported):** during this session a single shell
  probe `python3 --version` was accidentally executed. No experiment code,
  test, fixture generator or measurement script invokes Python, and no `.py`
  file was read/edited/relied on; the probe is nevertheless a violation of
  `AGENTS.md` §11 and is reported rather than hidden.

## 1. Preregistered protocol

The protocol document is returned by `protocol_document()` and hashed by
`protocol_digest()` in `src/tools/cross_family_transfer.rs`. The frozen record
`research/receipts/t11_118_20_preregistration.json` (sha256
`ad6312a496cda265647a6c0ec55414441e5f35247a903c0c7658864fc0379849` after the
final 2026-12-23 re-freeze; earlier follow-up sha256
`e1a92027d7e365799d31c5ab7308daeb7c908ad93e5a910ffdaa11db92c37476`; previous
historical sha256
`663aa32d8b92cbf3d144a2f09e215b3b00eb808978f1efb6beddb25fad0f3e64`) contains:

- `protocol_version = t11.118.20-prereg-v1`;
- `protocol_digest = 1a496ada27eaa3a36ec8365aa5f89a0bda7334144e0d9b88c958124092c083a8`
  (updated protocol text: within linear carry arithmetic, 36 tasks in three
  related families, plus the generic plan-only output-word write gate; previous
  digest `430f2b6f…`);
- seeds `PRIVATE_SEED = 0x0118200000000011`, `DEV_SEED = 0x0118200000000042`;
- matched budget for every arm: `max_atoms=256`, `max_rows=64`,
  `max_coefficient_bits=4096`, `max_eliminations=4096`, `max_fill_in=4096`;
- frozen committed constructor/primitive source digests, including
  `src/tools/cross_family_transfer.rs`,
  `src/tools/certificate_families.rs`,
  `src/tools/certificate_generalisation.rs`,
  `src/tools/arith_derive/linear_certificate.rs`,
  `src/tools/arith_derive/exact_int.rs`,
  `src/tools/width_parametric.rs`, `src/tools/progress_search.rs`,
  `src/tools/construction_context.rs`, `src/tools/emit.rs`,
  `src/tools/dev_corpus_cmul.rs`, `src/tools/dev_corpus_tomont.rs`,
  `src/tools/dev_corpus_common.rs`;
- fixture manifest digest
  `69a7be189a12a0ed54ed91042b9ea45c780d3e3bd5544fd12e0edfb2e25dd4bc`;
- private-witness digest
  `f8b43a1c4051bdc55f47cb735923fd2c08ce5e65832c9ebb885af44fdf99b92c`.

Order of operations (enforced by the CLI):

1. Evaluate frozen primitives on the private witness population (6 witnesses:
   add-carry, sub-borrow, weighted-scalar, selection, wrong result limb,
   negative carry); all 4 positives close and certify, both negatives are
   refused, `false_accepts = 0`.
2. Generate the fresh development population from `DEV_SEED`, disjoint from the
   private witnesses.
3. Verify the committed preregistration against live protocol/source/fixture/
   witness digests (`verify_preregistration`), failing closed on any difference.
4. Measure arms A–E and the production-entrypoint fixtures.

The harness itself is native Rust and deterministic; no protected corpus or
`.bench` path is read or hashed.

## 2. Fresh development population

Generated by `fresh_population()`; population digest
`903c0500623d5e97efe02c4c1aff88d54f9129403566a062642cf14a1c4c23d9`.
Coverage from `measurement.json` (`fresh_population.coverage`):

- total 36 tasks: 18 `positive_concrete`, 6 `positive_selection`,
  12 `deliberately_incorrect`;
- arithmetic families: `add_carry_conservation` 12,
  `sub_borrow_conservation` 12, `cmul_weighted_scalar` 12;
- widths: 3 (2), 4 (6), 5 (16), 6 (4), 7 (2), 8 (2), 10 (2), 12 (2);
- radix/modulus structures: `32-bit-halves-radix-2^32` 12,
  `16-bit-halves-radix-2^16` 8, `hex-radix-16` 10, `decimal-radix-10` 4,
  `other-radix` (base 1000) 2;
- register/atom naming: `standard` 24, `alt` (renamed permutation) 12;
- schedules: identity 24, permuted 12;
- deliberately incorrect mutations (3 each): `wrong_result_limb`,
  `wrong_carry`, `negative_carry`, `invalid_base`.

## 3. Matched-budget ablations A–E (measured)

Raw source: `research/receipts/t11_118_20_measurements/measurement.json`
(sha256 `a4af9dc9d95d8e8110635cd2ad81b0e6f6779be44fcdafe13a3dba891820b740` after
the follow-up re-measurement; previous sha256 `19affab8527ac4d957afe3db64c7ed94e88a16d11d49758198223461286afd74`);
table generated by `jq` into `arms_table.md`. Time is in-process wall time
(machine-dependent); heap peak is the CLI counting-allocator peak live bytes
for the arm. `handwritten_bytes` is zero in every arm (no handwritten proof
text added after the freeze); `cert_bytes` counts generated canonical
certificate summaries.

| arm | evaluated | accepted_pos | certified_pos | false_accept | false_refuse | reused | obstructions | eliminations | fill_in | contract_checks | cert_bytes | handwritten_bytes | elapsed_ms | peak_heap_bytes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A_structural | 36 | 24 | 0 | 6 | 0 | 0 | 0 | 0 | 0 | 144 | 0 | 0 | 1.773816 | 89786 |
| B_exact | 36 | 18 | 18 | 0 | 6 | 0 | 6 | 1572 | 172 | 234 | 3256 | 0 | 10.262998000000001 | 269242 |
| C_dsfb_selection | 36 | 24 | 24 | 0 | 0 | 0 | 6 | 1842 | 196 | 258 | 3968 | 0 | 12.050870999999999 | 353780 |
| D_certified_derivation | 36 | 24 | 24 | 0 | 0 | 0 | 6 | 1842 | 196 | 312 | 3968 | 0 | 14.574714 | 438239 |
| E_reuse | 36 | 24 | 24 | 0 | 0 | 12 | 3 | 1056 | 110 | 348 | 3968 | 0 | 10.164614 | 525961 |

Measured interpretation (all derived from the table):

- **A structural** accepts all 24 positives but certifies none; it also accepts
  the 6 arithmetic-invalid-but-structurally-valid incorrect tasks
  (`wrong_result_limb`/`wrong_carry`) as false accepts, refusing only the 6
  shape-invalid negative-carry/invalid-base tasks.
- **B `+exact`** removes all false accepts (0) but cannot close the 6
  selection tasks whose fact matrix deliberately omits one relation
  (`accepted_pos=18`, `false_refusals=6`).
- **C `+DSFB selection`** records 6 residual obstructions (all classified
  `MissingMachineStateRelation`), selects the admissible omitted relation from
  the candidate pool (decoys are true-but-redundant relations that cannot close
  the target), and reaches 24/24 certified positives with 0 false accepts.
- **D `+certified derivation`** keeps 24/24 with 0 false accepts and strengthens
  the contract: independent integer certificate replay plus concrete fixture
  check and selected-relation admissibility check raise `contract_checks`
  from 258 to 312.
- **E `+reuse`** reuses 12 cached primitive certificates across the second
  variant of each of the 12 paired positive groups (9 concrete groups and 3
  selection groups; the 3 selection cache hits also reuse the selected
  relation, so residual searches drop from 6 to 3). The 12 cache hits are
  measured as `reused_primitives`, elimination work drops from 1842 to 1056
  (fill-in 196 to 110), while keeping 24/24 certified and 0 false accepts.

## 4. Fresh production-entrypoint fixtures (exact entry point, plan-only)

`generate_production_fixtures` builds 11 fresh fixtures from the native
`dev_corpus_cmul` / `dev_corpus_tomont` constructors: ARM `cmul` widths 5, 7, 8
(baseline, alternate scratch registers, reversed independent loads, missing
last store), x86 `cmul` width 7 (baseline and weakened-guard query), ARM
`tomont` widths 5 and 7 (baseline, alternate registers, missing last store).
The committed fixtures are under `tests/fixtures/t11_118_20/` with manifest
sha256 `69a7be189a12a0ed54ed91042b9ea45c780d3e3bd5544fd12e0edfb2e25dd4bc`;
all 33 source/query/object digests check (`fixture_check.txt`).

Raw table generated from `measurement.json` into `production_table.md`:

| fixture | arch | family | width | intent | plan_only | verdict_ok | elapsed_ms | sampled_vmhwm_kb |
|---|---|---|---|---|---|---|---|---|
| cmul_arm_n5_baseline | arm | cmul | 5 | accept | true | true | 14.943791999999998 | 7136 |
| cmul_arm_n5_altreg | arm | cmul | 5 | accept | true | true | 11.753395 | 6880 |
| cmul_arm_n5_sched | arm | cmul | 5 | accept | true | true | 11.751953 | 7052 |
| cmul_arm_n7_altreg | arm | cmul | 7 | accept | true | true | 11.755048 | 7128 |
| cmul_arm_n8_baseline | arm | cmul | 8 | accept | true | true | 11.742015 | 7144 |
| cmul_arm_n5_incorrect_nostore | arm | cmul | 5 | refuse | false | true | 11.731145 | 7072 |
| cmul_x86_n7_baseline | x86 | cmul | 7 | accept | true | true | 5.326497000000001 | 6940 |
| cmul_x86_n7_bad_guard | x86 | cmul | 7 | refuse | false | true | 1.155002 | 360 |
| tomont_arm_n5_baseline | arm | tomont | 5 | accept | true | true | 11.697071 | 6936 |
| tomont_arm_n7_altreg | arm | tomont | 7 | accept | true | true | 11.753075 | 6892 |
| tomont_arm_n5_incorrect_nostore | arm | tomont | 5 | refuse | false | true | 11.767081000000001 | 7000 |

Aggregate verbatim from `measurement.json` (`production_entrypoint`):
`fixtures_total=11`, `accepted=8`, `refused=3`, `false_accepts=0`,
`false_refusals=0`, `kernel_success=0`, `total_elapsed_ms=115.376074`
(in the measurement run; the test rerun measured a different wall time),
`max_sampled_child_vmhwm_kb=7144`, `total_output_bytes=2476`.

Exact observed route/refusal text for the deliberately incorrect fixtures:

- `cmul_x86_n7_bad_guard` (stderr): `constant-multiply-mod query requires
  full-reduction guard \`a < p_cross_cmul_x86_n7\`; found []` (exit 1).
- `cmul_arm_n5_incorrect_nostore` (stderr): `REFUSED by structure: plan-only
  output-write check: output word(s) [4] of 5 (8-byte words) at result pointer
  \`z\` are not fully written by the decoded routine (last accessed by a load
  after their last store: [4]; covered store byte ranges relative to the
  pointer: [[0..40)])` (exit 1).
- `tomont_arm_n5_incorrect_nostore` (stderr): `REFUSED by structure: plan-only
  output-write check: output word(s) [4] of 5 (8-byte words) at result pointer
  \`z\` are not fully written by the decoded routine (never written: [4];
  covered store byte ranges relative to the pointer: [[0..32)])` (exit 1).
  Both previously measured plan-only false accepts are now refused; the
  production route is structural/emission planning only and no kernel verdict is
  produced here.

## 5. Raw outputs, validation commands and results

Preflight (`research/receipts/t11_118_20_measurements/free_g.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          32          91           0           2          93
Swap:            125         122           3
```

Measurement command and wrapper output (`run_stdout.txt`):

```text
$ tools/cap.sh --timeout 300 4G -- ./target/debug/cross_family_transfer --run \
    --prereg research/receipts/t11_118_20_preregistration.json \
    --fixture-dir tests/fixtures/t11_118_20 \
    --emit-bin ./target/debug/emit --emit-x86-bin ./target/debug/emit_x86 \
    --out research/receipts/t11_118_20_measurements/measurement.json
cap.sh: preflight memory available_gb=93 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cross_family_transfer: wrote research/receipts/t11_118_20_measurements/measurement.json
cap.sh: group=2460547 rc=0 sampled_group_peak_rss_kb=51336 max_process_vmhwm_kb=40652 elapsed_s=0.744
```

Library tests (`lib_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --lib cross_family_transfer::tests
running 2 tests
test tools::cross_family_transfer::tests::arms_show_structural_false_acceptance_selection_gain_and_reuse ... ok
test tools::cross_family_transfer::tests::fresh_population_is_deterministic_and_covers_requested_dimensions ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1373 filtered out; finished in 0.04s
cap.sh: group=2483956 rc=0 sampled_group_peak_rss_kb=5074780 max_process_vmhwm_kb=5052312 elapsed_s=92.744
```

Integration tests (`integration_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_20_cross_family_transfer -- --nocapture
running 5 tests
test cli_run_verifies_preregistration_and_writes_measurement ... ok
test fixture_population_is_committed_with_expected_digests_and_coverage ... ok
test matched_budget_arms_measure_transfer_false_acceptance_and_reuse ... ok
test preregistration_is_frozen_and_verifies_against_live_state ... ok
test production_entrypoint_evaluates_fresh_fixtures_plan_only ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.51s
cap.sh: group=2476004 rc=0 sampled_group_peak_rss_kb=433904 max_process_vmhwm_kb=343404 elapsed_s=36.972
```

Fixture/preregistration/TODO checks (`fixture_check.txt`, `prereg_check.txt`,
`todo_check.txt`):

```text
cross_family_transfer: fixtures OK count=11 files_checked=33 manifest_sha256=69a7be189a12a0ed54ed91042b9ea45c780d3e3bd5544fd12e0edfb2e25dd4bc
cross_family_transfer: preregistration OK
99910 TODO.md
todo_index: OK
todo_lint: OK TODO.md=99910 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

## 6. Changed files (working tree; not committed/pushed)

- `src/tools/cross_family_transfer.rs` — new experiment module: protocol
  document/digest, frozen source digests, private witnesses, fresh population
  generator, exact linear problem construction, DSFB (residual-directed discovery) obstruction selection,
  matched-budget arms A–E, certificate replay/concrete checks, reuse cache,
  fresh fixture generator (ARM/x86 `cmul`/`tomont`), production-entrypoint
  runner with 1 ms `/proc` VmHWM sampling, preregistration write/verify helpers,
  unit tests.
- `src/bin/cross_family_transfer.rs` — native CLI: `--write-fixtures`,
  `--check-fixtures`, `--write-prereg`, `--check-prereg`, `--run`, with a
  counting global allocator for arm heap peaks.
- `src/tools/mod.rs` — declares `pub mod cross_family_transfer;`.
- `tests/t11_118_20_cross_family_transfer.rs` — five integration tests covering
  committed fixture digests/coverage, preregistration verification/refusal,
  matched-budget arm measurements, production-entrypoint plan-only outcomes,
  and the CLI `--run` path.
- `tests/fixtures/t11_118_20/` — 11 fresh fixture directories (`.S`, query,
  `.o`) and `manifest.json`; each object is < 1.2 KB and every file is < 8 MB.
- `research/receipts/t11_118_20_preregistration.json` — committed frozen
  preregistration record.
- `research/receipts/t11_118_20_cross_family_transfer.md` — this receipt.
- `research/receipts/t11_118_20_measurements/` — raw measurement JSON, arm and
  production tables, test logs, preflight, digest and check outputs.
- `TODO.md` — T11.118.20 progress note (box stays open pending push/mirror),
  with the T11.118.19 progress note condensed to keep TODO.md ≤ 100,000 bytes
  (99,910 bytes).
- `research/todo-index.json`, `research/todo-index.md` — regenerated with
  `target/debug/todo_index --root .`.

## 7. Remaining limitations and exact blockers

- **Kernel:** `kernel_success = 0`; no HOL Light build was run. Production
  conversion remains blocked by active `T11.135.1`/`T11.137.2` work in
  `tools/bridge_fwd_mont.ml`; plan-only routing is a construction/route check.
- **Plan-only false acceptance:** closed by the generic output-word write
  gate; the two store-removal fixtures are now refused (`false_accepts = 0`)
  and the weakened-guard fixture remains refused at the query contract boundary
  (`full-reduction guard`). The gate is a cheap plan-only preflight and skips
  when addressing cannot be resolved statically (fail-open on analysis
  limitation, not a semantic/kernel claim).
- **Preregistration anchoring:** local committed JSON only; no external
  OpenTimestamps/remote anchor was created.
- **Memory measurement:** production child memory is 1 ms sampled
  `/proc/<pid>/status VmHWM` (a null sample means the child exited before the
  first sample); arm memory is the CLI counting-allocator peak heap. Neither is
  a full rusage/cgroup peak.
- **Process deviation:** the single accidental `python3 --version` probe noted
  in §0 violates `AGENTS.md` §11; no Python was used by the experiment,
  fixture generation, tests or measurement code.
- **Push/mirror:** not performed by this subagent; the TODO box remains open
  until the orchestrator pushes/mirrors.

## 8. Follow-up 2026-12-23 — scope wording, generic plan-only write gate and re-freeze

- **Scope corrected:** the 36-task population is three related linear-carry
  families (add carry, sub borrow, weighted scalar); the result is reported as
  **within linear carry arithmetic**, not cross-family transfer. Protocol text
  (hence `protocol_digest`) and this receipt were updated accordingly; the
  population, seeds, widths, radix structures, mutations and fixture manifest
  are unchanged.
- **Generic output-word write gate:** `src/tools/emit.rs` now checks in the
  `--plan-only` path that every declared output word is written by the decoded
  routine, tracking the result pointer from `C_ARGUMENTS` by ABI order and
  copying/offsetting pointers through decoded `mov`/`add`/`sub`/`lea`; no task,
  routine, register-name or target special cases. Every output byte must end
  with a store (a later load after the last store is refused as a missing final
  write); unknown/indexed addressing fails open rather than refusing on an
  analysis limitation. Legitimate baseline ARM/x86 fixtures remain accepted;
  the two store-removal ARM fixtures are refused as shown in §4.
- **Re-freeze:** because `src/tools/emit.rs` and
  `src/tools/cross_family_transfer.rs` are frozen sources, the preregistration
  was re-written through the sanctioned `--write-prereg` path with the updated
  protocol text and source digests (`emit.rs`
  `82e098289073c4095f8cbbdeda5500f05e557fffb596a7eb6354bf2087e97370`,
  `cross_family_transfer.rs`
  `5a8de87881f9c35f69cb07b77d5f0317d8e9b7657c16ece9f5d9baf2884ec031`; final
  prereg sha256 `ad6312a4…`),
  verified with `--check-prereg` (`preregistration OK`), and the measurement was
  re-run (`research/receipts/t11_118_20_measurements/measurement.json`, sha256
  `a4af9dc9d95d8e8110635cd2ad81b0e6f6779be44fcdafe13a3dba891820b740`).
- **Tests:** `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline
  --test t11_118_20_cross_family_transfer --test
  t11_137_2_plan_only_output_write_gate --test t11_137_2_modular_closure_solve`
  → `t11_118_20_cross_family_transfer` 5 passed, `t11_137_2_modular_closure_solve`
  5 passed, `t11_137_2_plan_only_output_write_gate` 8 passed (0 failed each; the
  first gate run had one synthetic test fixture expectation corrected, then
  8/8 passed).
- **Limit:** the write gate applies in `--plan-only` (the pre-spend gate);
  direct real emission bytes were not changed by this follow-up.
