# XCII.644 — T11.104.7 proof-producing schedule normalisation

**Task:** T11.104.7 (P0), priority 2 — make the canonical relational
representation invariant under valid topological reorderings of independent
operations, with the reordering transformation carrying proof obligations.

**Branch/state:** `staging`, HEAD verified `c9e053d280533f3521eed545a2ea8fbf3251094b`
(`git rev-parse HEAD`).

**Files written:**

- `src/tools/arith_derive/schedule.rs` (new module)
- `src/tools/arith_derive/mod.rs` (module registration and re-export)
- `tests/schedule_normalisation.rs` (new integration test target)
- `research/axis-a/current-emission.csv` (via `tools/emission_census.py` only)
- `research/axis-a/evidence-dimensions.csv` (via `tools/evidence_dimensions.py` only)
- generated `research/DASHBOARD.md`, `research/dashboard.json`,
  `research/CLAIMS.md` metrics block (written by the mandated
  `python3 tools/research_dashboard.py`; no hand edits)
- this receipt

`src/tools/emit.rs` and every emitting code path were left untouched.  No HOL
process was run.

## Design

`normalise_schedule(arch, &[Step]) -> Result<NormalisedSchedule, ScheduleRefusal>`
is public from `tekmerion::tools::arith_derive`.

- **Typed obligations** (`ScheduleObligation`):
  `RegisterReadWriteConflict` (RAW/WAR), `RegisterWriteWriteConflict`,
  `FlagOrCarryDependency`, `MemoryAliasing`, `UnknownMemory`, `ControlFlow`,
  `IntermediateStateObservability`, and `UnsupportedSemantics`.  Each has a
  `class()` returning `ScheduleObligationClass`; `Display` renders a named
  explanation.
- **Conservative effect model.** Write registers, flag writes, memory writes
  and control flow come from `derive::instruction_effects` (which fails closed
  on an unknown mnemonic).  The read set is derived conservatively from operand
  register tokens (including destination operands and memory-addressing
  registers) plus documented implicit reads (`mul`/`div` read `rax`/`rdx`,
  stack ops read `rsp`, ARM link ops read `x30`).  Flag reads/writes use the
  existing `default_semantics` / `x86_semantics` tables plus the documented
  flag readers (`cmov*`, `set*`, conditional branches, ARM `csel`/`cset`
  family, rotate-with-carry).  Two memory reads may commute; a memory write
  conflicts with any memory access; implicit stack memory reports
  `UnknownMemory`.  Traps/fences/wait/landing-pad markers report
  `IntermediateStateObservability`.
- **Deterministic, architecture-neutral core.** The canonical key is
  `(normalised mnemonic, operands, raw text, address tie-breaker)`; it never
  depends on slice position, routine name, task id, or a special register name.
- **All-or-nothing canonicalisation.** Every ordered pair is checked.  If any
  pair returns an obligation, the original sequence is returned unchanged with
  the deduplicated obligations.  If every pair is obligation-free, adjacent
  swaps to the canonical order are recorded as `DischargedSwap` witnesses.
  Unknown mnemonics and control flow refuse the whole slice via
  `ScheduleError`/`ScheduleRefusal`.
- **Validation.** `validate_reordering(arch, original, proposed)` checks the
  same multiset of full `Step` values (handling duplicates via stable
  occurrence matching), modelled semantics, and that every pair with an
  obligation in the original order is not inverted in the proposed order
  (topological/dependency-edge check).
- **Tests.** `tests/schedule_normalisation.rs` covers both x86 and ARM
  independent loads sharing one normal form, ARM `adds`/`adcs` and x86
  `add`/`adc` flag obligations, x86 RAW register conflict, x86/ARM memory
  write/read, control-flow refusal, unsupported mnemonic refusal,
  intermediate-state/unknown-memory obligations, validation rejection of
  non-permutations, and idempotence.

## Validation outputs (verbatim)

### `free -g`

```text
               total        used        free      shared  buff/cache   available
Mem:             125          31          87           0           7          93
Swap:            125          58          66
```

### `tools/cap.sh 12G -- cargo test --offline --test schedule_normalisation`

```text
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 21s
     Running tests/schedule_normalisation.rs (target/debug/deps/schedule_normalisation-f36eec65f4bc81b2)

running 10 tests
test a_control_flow_instruction_is_refused_with_the_named_obligation ... ok
test a_carry_chain_is_not_reordered_and_reports_the_flag_obligation ... ok
test an_unsupported_mnemonic_is_refused_with_the_named_obligation ... ok
test a_memory_write_read_pair_is_not_reordered ... ok
test a_register_raw_conflict_is_not_reordered_and_reports_the_register_obligation ... ok
test independent_arm_loads_share_one_normal_form ... ok
test state_observing_and_unknown_memory_pairs_report_their_obligations ... ok
test normalisation_is_idempotent ... ok
test validation_rejects_non_permutations_and_accepts_safe_swaps ... ok
test independent_x86_value_operations_share_one_normal_form ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=3934267 rc=0 sampled_group_peak_rss_kb=8037688 max_process_vmhwm_kb=5526916
```

### `tools/cap.sh 12G -- cargo test --offline --lib arith`

Full log saved at `.bench/xcii644/lib_arith.log`; tail verbatim:

```text
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_system_stays_within_default_budgets_at_widths_4_to_9 ... ok

test result: ok. 379 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 0.72s

cap.sh: group=3937608 rc=0 sampled_group_peak_rss_kb=1286568 max_process_vmhwm_kb=1407272
```

### `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`

```text
    Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.94s
cap.sh: group=3933456 rc=0 sampled_group_peak_rss_kb=2405992 max_process_vmhwm_kb=238572
```

### `tools/cap.sh 12G -- cargo build --offline`

```text
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 20.46s
cap.sh: group=3938135 rc=0 sampled_group_peak_rss_kb=6421396 max_process_vmhwm_kb=3830796
```

### Census refresh

The brief's command used `.bench/xcii613/tasks.txt`; that file exists and has
272 tasks, but the HEAD census has 273 rows (it predates the newer
`x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` row).  Running the mandated command
first gave rc=0 (`census.log`), then the dashboard refused because the
unrefreshed `cmadd` row carried an older emitter digest:

```text
research_dashboard: ERROR: current-emission.csv has multiple emitters for arch x86
```

The repository's current 273-task census list is
`.bench/xcii636/tasks_census.txt` (used by the prior cmadd coverage receipt).
The census was therefore refreshed via the same sanctioned tool with that
current list (log `.bench/xcii644/census273.log`).

Command (brief form, 272-task list):

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii613/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
```

Verbatim head/tail:

```text
wrote research/axis-a/current-emission.csv rows=273
compiler_revision c9e053d280533f3521eed545a2ea8fbf3251094b
emitter_source_sha256 27596a0da51da76eb279105c3fe5bbb7c98ba65c70c0ea6c8eb48bd243b7ad19
  arm.bignum_add.BIGNUM_ADD_CORRECT emitted=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 audit=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 matches=yes emitter=962f78c69353b5a026e164f975e95bebe245659bda53e866a37de1bf490a8650
  arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT emitted=990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1 audit=990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1 matches=yes emitter=962f78c69353b5a026e164f975e95bebe245659bda53e866a37de1bf490a8650
  x86.word_min.WORD_MIN_CORRECT emitted=49ff363502f2a48582ca1985d194c41750163bea7ef5d5664116895da3c7e008 audit=49ff363502f2a48582ca1985d194c41750163bea7ef5d5664116895da3c7e008 matches=yes emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41 matches=no emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
  x86.word_popcount.WORD_POPCOUNT_CORRECT emitted=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 audit=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 matches=yes emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
cap.sh: group=3939955 rc=0 sampled_group_peak_rss_kb=336724 max_process_vmhwm_kb=191612
```

Command (current 273-task list `.bench/xcii636/tasks_census.txt`):

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii636/tasks_census.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
```

Verbatim head/tail:

```text
wrote research/axis-a/current-emission.csv rows=273
compiler_revision c9e053d280533f3521eed545a2ea8fbf3251094b
emitter_source_sha256 27596a0da51da76eb279105c3fe5bbb7c98ba65c70c0ea6c8eb48bd243b7ad19
  arm.bignum_add.BIGNUM_ADD_CORRECT emitted=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 audit=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 matches=yes emitter=962f78c69353b5a026e164f975e95bebe245659bda53e866a37de1bf490a8650
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41 matches=no emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
  x86.word_popcount.WORD_POPCOUNT_CORRECT emitted=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 audit=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 matches=yes emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
  x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes emitter=9a63e7035787134f6c2b6edf05d2cae97fa6dc64fb647c7dca62885b9b8e326a
cap.sh: group=3947258 rc=0 sampled_group_peak_rss_kb=337168 max_process_vmhwm_kb=191524
```

Census diff scope against `HEAD` (script output
`.bench/xcii644/census_diff_scope.txt`):

```text
rows old/new 273 273
task_sets_identical True
task 0
emission_path 0
emitted_sha256 0
audit_sha256 0
matches 0
command 0
compiler_revision 273
emitter_sha256 273
emitter_bytes_sha256 273
emitter_source_sha256 273
emitted_identical True
audit_identical True
matches_identical True
matches_yes 227 no 46
```

Only the four identity columns changed; every emitted/audit digest, match
verdict, command, emission path and task set is unchanged.

### `tools/cap.sh 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv`

```text
refreshed research/axis-a/evidence-dimensions.csv
  rows 273
  changed 1
  emitter_source_sha256 27596a0da51da76eb279105c3fe5bbb7c98ba65c70c0ea6c8eb48bd243b7ad19
cap.sh: group=3954217 rc=0 sampled_group_peak_rss_kb=33444 max_process_vmhwm_kb=34852
```

After the final 273-task census, this refresh left
`research/axis-a/evidence-dimensions.csv` with no diff against `HEAD`
(`git diff -- research/axis-a/evidence-dimensions.csv | wc -l` printed `0`).

### Dashboard

```console
$ python3 tools/research_dashboard.py
```

```text
research_dashboard: wrote research/DASHBOARD.md (26337 bytes), research/dashboard.json (49110 bytes), updated research/CLAIMS.md metrics block; accepted=273/898 unsupported=625
```

```console
$ python3 tools/research_dashboard.py --check
```

```text
research_dashboard: OK (accepted=273/898, unsupported=625; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

### Non-regression for emitted answers

```console
$ tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py
```

```text
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=3954534 rc=0 sampled_group_peak_rss_kb=200264 max_process_vmhwm_kb=190968
```

## Outcome

- `normalise_schedule`, `validate_reordering`, `swap_obligations` and the typed
  obligation/result types are public in `arith_derive`.
- All 10 schedule-normalisation tests pass; `--lib arith` 379 passed; clippy
  `-D warnings` rc=0; non-regression `total=30 diff=0`.
- Census refreshed via `tools/emission_census.py`: 273 rows, only identity
  columns changed, `matches_yes 227 no 46`; dimensions refreshed via
  `tools/evidence_dimensions.py`; dashboard `--check` OK.
- No blocker remains on this task.  `TODO.md` was not modified.
