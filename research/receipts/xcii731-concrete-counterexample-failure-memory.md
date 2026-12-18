# XCII.731 — T11.116.9 concrete counterexample search and failure-memory feedback

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, verified dispatch
HEAD `5309448e` (`5309448e0ee738a770bc9bb038be58ed20954733`).  Task
**T11.116.9 (P0)**: milliseconds-scale rejection before the kernel and
failure-memory feedback.

- Implementation commit: `7091a6ea`
  (`7091a6ea8942fec67498c486b791fdd2045d269b`) — "T11.116.9: add concrete
  counterexample search and failure-memory export"
- Branch: `staging`
- Task: T11.116.9 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.9, XCII.721 profiling,
  XCII.724 instruction simulation cache, `research/failures`,
  `dev/failure_store/store.py`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=7091a6ea8942fec67498c486b791fdd2045d269b branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added a standalone ARM64-subset concrete instruction model and counterexample
search (`tools/concrete_counterexample.py`) that rejects known false routines
and a false claimed specification in **0.1701–1.6331 ms median** (100 in-process
runs; minimisation raises total to 1.7660–3.0042 ms median) while returning an
explicit bounded/coverage-limited "no counterexample found" for the correct
routine (413 cases, 8.8602 ms median) and refusing malformed/unsupported input
fail-closed; added a deterministic failure-memory query/export
(`tools/failure_memory.py`, committed `research/failure-memory/{export.json,prompt.txt}`)
that surfaces the committed empirical dead ends and obstruction classes,
drops protected target ids and prohibited terms in full with a post-export
scan, and exports a prompt-ready text block; 14 new tests pass; full discovery
284 tests pass (skipped=1); no `src/**` change, frozen manifests unchanged,
proof exposure log 0; no coverage/reserve/kernel-speedup or correctness-proof
claim.

## 2. Files added/changed (implementation commit `7091a6ea`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/concrete_counterexample.py` | standalone ARM64-subset concrete model, built-in `add_mod_mersenne` task family (width 1–4, variants, false-spec reference), bounded greedy minimiser, CLI (`demo`, `search`, `benchmark`) | `ff8d76069c21766732c927bedec02c2d0669ea0e9459e0d9354e33896206b3d3` |
| `tools/failure_memory.py` | deterministic failure-store query/export, known dead ends, obstruction classes, protected/prohibited leakage filter, prompt renderer, CLI (`export`, `check`, `prompt`, `query`) | `d93b879d27b60c92c27140275d024cc2306aae935847caffd4025d1d5ecc1469` |
| `tests/test_concrete_counterexample.py` | 8 deterministic tests: correct no-counterexample coverage, mutant/false-lemma rejection + timing bound + reproduction, alias safety, refusals, determinism/budget, width parameterisation, CLI exit codes/benchmark | `29dc3565d1285e0551bd6dd814c6ea28a84b5c61ca0dd6de7500a7b750edd3b5` |
| `tests/test_failure_memory.py` | 6 deterministic tests: committed export/check/determinism, query filters, leakage scan, synthetic dead-end surfaced + protected/prohibited records dropped, tamper detection | `b5b8842ff2000a78aad8d384d6379f4b5aa30cea6874caaceba64326ba60f776` |
| `research/failure-memory/export.json` | committed deterministic export of the real failure store (451 lines) | `a6e148c9c96b5c44f90886c4ec7f36af6fcd9485be974674b61819985b4a13e0` |
| `research/failure-memory/prompt.txt` | committed prompt-ready rendering of the same sanitized export (65 lines) | `b733c2c4c6c6d03b8f79b9a8395d88ff5913b0998492935ee3e9a1f2a8b8abf5` |
| `research/failure-memory/README.md` | generated-file boundary and commands | `d0ebb6b61095fa3bbe5c2522a50445d112760e2ec108a7c1a76f6c819070b6a1` |

No `src/**` file changed (no refreeze/identity protocol triggered):

```text
$ git --no-pager diff --name-only 5309448e 7091a6ea -- src research/sealed/frozen.json research/sealed/sealed-clean | wc -l
0
```

Frozen sealed-clean manifests/metas and `research/sealed/frozen.json` were
verified unchanged without rebuilding:

```text
arm: manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 recorded=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 freeze_ok=True manifest_ok=True meta_pins_ok=yes
x86: manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc recorded=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc freeze_ok=True manifest_ok=True meta_pins_ok=yes
sealed/frozen.json file_sha256=72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578
sealed/frozen.json manifest_sha256=4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
```

## 3. Concrete counterexample search

**Model subset.**  `arm` (AArch64) only: `x0..x30`/`xzr` 64-bit registers,
little-endian byte-addressed memory (loads/stores use 8 bytes; alias/overlap is
exact), condition flags `N,Z,C,V`, straight-line control flow with mandatory
final `ret`.  Supported mnemonics: `nop`, `ret`, `mov`, `movz`, `movk`, `add`,
`adds`, `adc`, `adcs`, `sub`, `subs`, `sbc`, `sbcs`, `mul`, `umulh`, `and`,
`orr`, `eor`, `neg`, `cmp`, `cmn`, `csel`, `ldr`, `str`, `ldp`, `stp`.
Branches, sub-word registers, shifts other than `movz`/`movk` imm shifts,
labels, floating point and every other mnemonic/architecture are refused with
typed reasons (`unsupported-instruction`, `unsupported-register-width`,
`unsupported-condition`, `unsupported-arch`, `malformed-*`, `empty-routine`,
`missing-ret`, `instruction-after-ret`, `bad-alias-mode`, `bad-width`).  The
model is a development oracle for generated bignum routines, not a full ISA
emulator, and no human proof/path tree is read.

**Built-in task family.**  `AddModMersenneTask(width, variant, reference_kind)`
is parameterised over width 1–4 and the public modulus class
`p = 2^(64n) - 1`, with `variant` in `correct`, `missing_carry` (drops the
carry-in on the top limb) and `interleaved` (stores each limb before loading
later inputs, an alias defect), and `reference_kind` in `true`
(`(a+b) MOD p`) or `no_reduction` (a false claimed specification that wraps
without reducing).  Inputs are a tuple of `2n` little-endian 64-bit words
(`a` limbs then `b` limbs); the task is a template for other routine/reference
pairs, not a claim that all constructor families are parameterised.

**Inputs covered.**  Deterministic seed (default `11609`), boundary cases
(0, 1, p, p-1, single bits/limbs, alternating patterns), explicit carry cases
(per-limb carry, double max, carry out of top, sum = p, sum = B^n), random
64-bit cases, and seven alias modes (`disjoint`, `exact_a`, `exact_b`,
`forward_a`, `forward_b`, `backward_a`, `backward_b`, where base addresses are
`a=0x10000`, `b=0x20000`, `z=0x30000` or overlap by ±8 bytes).  Coverage counts
by input kind and alias mode are returned.

**Counterexample format (`tekmerion.concrete-counterexample-search/v1`).**
The result has `status` in `counterexample` / `no_counterexample_found`,
`rejected`, `proves_correct` (always false), `bounded`/`coverage_limited`
(always true), `seed`, `routine_sha256`, `instruction_count`,
`cases_run`/`cases_planned`, `budget_exhausted`, `elapsed_ms`, `detection_ms`,
`minimization_ms`, `total_ms`, `coverage`, `counterexample` (or null) and
`limits`.  A counterexample contains `alias_mode`, `input_kind`,
`values_u64`/`values_hex`, `expected_u64`/`expected_hex`,
`observed_u64`/`observed_hex`, `spec`, `original`, `minimized_case`,
`minimized`, and `minimization` (`method=bounded-greedy-word-zero/small/msb-bit-clear/alias-simplify`,
`trials`, `budget`, `budget_exhausted`, `global_minimum_claimed=false`).
Minimisation is bounded greedy, not a global minimum; the minimised case is
re-executed and is emitted only if it still disagrees.  A failed execution,
unsupported instruction or malformed routine is a typed refusal, never
"no counterexample found".

**Demo output (actual, capped command):**

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111169/sessions.jsonl \
  tools/cap.sh 16G -- python3 tools/concrete_counterexample.py demo \
  --width 2 --seed 11609 --random-cases 32
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1263456 rc=0 sampled_group_peak_rss_kb=25824 max_process_vmhwm_kb=27936 elapsed_s=0.063
all_expectations_met=True seed=11609 width=2 random_cases=32
correct: status=no_counterexample_found rejected=False proves_correct=False cases_run=413 cases_planned=413 detection_ms=None total_ms=9.2372
missing_carry: status=counterexample rejected=True proves_correct=False cases_run=7 cases_planned=413 detection_ms=0.246 total_ms=1.8649
  alias_mode=disjoint minimized=True values_hex=['0x0000000000000001', '0x0000000000000000', '0xffffffffffffffff', '0x0000000000000000'] expected_hex=['0x0000000000000000', '0x0000000000000001'] observed_hex=['0x0000000000000000', '0x0000000000000000']
interleaved_alias: status=counterexample rejected=True proves_correct=False cases_run=68 cases_planned=413 detection_ms=1.6911 total_ms=1.9006
  alias_mode=forward_a minimized=True values_hex=['0x0000000000000001', '0x0000000000000000', '0x0000000000000000', '0x0000000000000000'] expected_hex=['0x0000000000000001', '0x0000000000000000'] observed_hex=['0x0000000000000001', '0x0000000000000001']
false_lemma_no_reduction: status=counterexample rejected=True proves_correct=False cases_run=5 cases_planned=413 detection_ms=0.1823 total_ms=3.1545
  alias_mode=disjoint minimized=True values_hex=['0xffffffffffffffff', '0xffffffffffffffff', '0x0000000000000000', '0x0000000000000000'] expected_hex=['0xffffffffffffffff', '0xffffffffffffffff'] observed_hex=['0x0000000000000000', '0x0000000000000000']
refusal empty_routine: refused=True reason=empty-routine
refusal missing_ret: refused=True reason=missing-ret
refusal unsupported_mnemonic: refused=True reason=unsupported-instruction
refusal unsupported_arch: refused=True reason=unsupported-arch
refusal malformed_operand: refused=True reason=malformed-operand-count
```

**Measured timings** (`.bench/t1111169/benchmark.json`, in-process
`time.perf_counter_ns`, width 2, seed 11609, 32 random cases, n=100 per
scenario; values copied verbatim from `.bench/t1111169/benchmark_summary.txt`):

```text
schema=tekmerion.concrete-counterexample-search/v1 repeats=100 width=2 seed=11609 random_cases=32
correct/true statuses=no_counterexample_found | first_failure_or_full_search n=100 min=8.7185 median=8.8602 mean=8.8660 p95=8.9444 max=9.4084 ms | total_with_minimisation n=100 min=8.7218 median=8.8640 mean=8.8697 p95=8.9502 max=9.4178 ms
missing_carry/true statuses=counterexample | first_failure_or_full_search n=100 min=0.2081 median=0.2144 mean=0.2156 p95=0.2278 max=0.2564 ms | total_with_minimisation n=100 min=1.7372 median=1.7660 mean=1.7713 p95=1.8257 max=1.8614 ms
interleaved/true statuses=counterexample | first_failure_or_full_search n=100 min=1.6134 median=1.6331 mean=1.6350 p95=1.6460 max=1.7778 ms | total_with_minimisation n=100 min=1.8069 median=1.8298 mean=1.8316 p95=1.8449 max=1.9785 ms
correct/no_reduction statuses=counterexample | first_failure_or_full_search n=100 min=0.1665 median=0.1701 mean=0.1708 p95=0.1782 max=0.1846 ms | total_with_minimisation n=100 min=2.9554 median=3.0042 mean=3.0074 p95=3.0574 max=3.1122 ms
```

The capped benchmark command:

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111169/sessions.jsonl \
  tools/cap.sh 16G -- python3 tools/concrete_counterexample.py benchmark \
  --width 2 --seed 11609 --random-cases 32 --repeats 100
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1255039 rc=0 sampled_group_peak_rss_kb=28488 max_process_vmhwm_kb=28488 elapsed_s=1.597
```

These are isolated in-process Python timings on a tiny built-in routine and
input schedule; they are not a HOL/kernel speedup or a claim about any
s2n-bignum target.

## 4. Failure-memory query and export

`tools/failure_memory.py` loads the committed failure store through
`dev/failure_store/store.py` (`verify()` must be clean), plus the committed
protected reserve manifests (`research/axis-a/sealed-reserve.json` and the
archived v1–v3 lists; 40 unique ids) and the sealed-clean allowlist prohibited
terms (27 unique terms including path fragments).  It exports:

- `known_dead_ends`: the three committed empirical `negative_knowledge` entries
  with `id`, `kind`, `authority`, `domain`, `statement`, `attempts`,
  `scheduling_weight`, `may_exclude` (all false), `exclusion_authority`
  (`scheduling_weight_only`), `events`, derived `tasks`, `evidence` and
  `source_record`;
- `failure_events`: all 10 committed event summaries with kind/epistemic
  category/logical_invalidity/effective status (none is a refutation);
- `obstruction_classes.failure_store`: observed event/dead-end classes with
  counts and categories (`assurance_refusal`, `implementation_defect`,
  `mathematical_residual`, `representation_mismatch`,
  `resource_exhaustion`, `semantic_gap`);
- `obstruction_classes.linear_certificate`: the six `ObstructionClass`
  variant names parsed from `src/tools/arith_derive/linear_certificate.rs`
  (`MissingMachineStateRelation`, `InsufficientCarryRepresentation`,
  `MissingAccumulatorBound`, `DependencyLostAtComposition`,
  `NonlinearOrOutsideFragment`, `Unclassified`);
- `prompt`: a deterministic plain-text rendering, also written as
  `research/failure-memory/prompt.txt`.

**Leakage filter.**  Any record with an exported string containing a protected
reserve target id or a prohibited term is dropped in full (no in-place
redaction).  Counts and generic reasons only (`protected-target-hint`,
`prohibited-term`) are emitted, never the matched value.  The complete JSON
and prompt text are post-scanned fail-closed.  Query filters (`--kind`,
`--domain`, `--task`, `--event`, `--authority`) are deterministic and never
change authority.  No proof tree, `.bench` artifact or human proof file is
read.

Actual committed export check output (capped):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111169/sessions.jsonl \
  tools/cap.sh 16G -- python3 tools/failure_memory.py check
failure_memory: check=ok dead_ends=3 events=10 obstruction_classes=6 linear_classes=6 dropped_records=0 protected_targets=40 prohibited_terms=27
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1263511 rc=0 sampled_group_peak_rss_kb=25712 max_process_vmhwm_kb=26176 elapsed_s=0.044
```

Actual query behavior on the committed store:

```text
$ python3 tools/failure_memory.py query --kind semantic_gap
query kind=semantic_gap counts={'failure_events': 1, 'known_dead_ends': 2, 'obstruction_classes': 1}
dead_end id=262769c80deebfff32f3b680f87fcde21d52cb0f347a444120bc359dacdf82db kind=semantic_gap authority=empirical_strategy_failure may_exclude=False exclusion_authority=scheduling_weight_only domain=x86 typed lift: memory destination without a typed stored-limb address
dead_end id=92152724023468a4a9abcb85e50750ef9c18e8991508d8243f1e840d74128b3b kind=semantic_gap authority=empirical_strategy_failure may_exclude=False exclusion_authority=scheduling_weight_only domain=x86 madd answer path: nested-only phase assembly
obstruction_classes=['semantic_gap']
```

The synthetic integration test adds one clean known dead end and two leaky
records (one naming an active protected reserve target, one naming the
prohibited `Mont_help` term).  Its assertions require the clean dead end to be
surfaced, both leaky events and both leaky dead ends to be dropped
(`dropped_reasons={'prohibited-term': 2, 'protected-target-hint': 2}`), and the
serialised export + prompt to contain neither forbidden string.

## 5. Tests and actual outputs

Targeted tests (14 passed):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111169/sessions.jsonl \
  tools/cap.sh 16G -- python3 -m unittest tests.test_concrete_counterexample tests.test_failure_memory -v
test_alias_mutant_rejected_and_correct_routine_agrees_on_same_case ... ok
test_cli_demo_search_and_refusal_exit_codes ... ok
test_correct_routine_finds_no_counterexample_with_coverage ... ok
test_determinism_and_budget_limit_never_accept ... ok
test_false_lemma_rejected ... ok
test_known_false_mutant_rejected_quickly ... ok
test_malformed_and_unsupported_refused ... ok
test_width_parameterisation ... ok
test_check_command_and_query_filters ... ok
test_committed_export_and_prompt_are_current_and_deterministic ... ok
test_no_protected_or_prohibited_terms_in_committed_export ... ok
test_export_check_detects_tamper ... ok
test_filter_public_query_does_not_leak_or_exclude ... ok
test_known_dead_end_surfaced_and_leaky_records_dropped ... ok
----------------------------------------------------------------------
Ran 14 tests in 0.157s
OK
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1255122 rc=0 sampled_group_peak_rss_kb=25464 max_process_vmhwm_kb=26936 elapsed_s=0.203
```

Full discovery (284 tests, skipped=1):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111169/sessions.jsonl \
  tools/cap.sh 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 284 tests in 27.538s

OK (skipped=1)
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1255176 rc=0 sampled_group_peak_rss_kb=227560 max_process_vmhwm_kb=241344 elapsed_s=27.608
```

## 6. Resource record, proof access, lint and dashboard

`free -g` before the work: total 125, free 7, buff/cache 52, available 62 GiB
(≥ 3 × 16 GiB = 48 GiB); `df -BG /mnt/1tb_kingston` available 101 GiB.  Every
measurement, test and full discovery ran through `tools/cap.sh ... 16G`, one
heavy process at a time; no cap fired.  The final ledger
(`.bench/t1111169/sessions.jsonl`) recorded 9 capped sessions (including nested
capped invocations from tests inheriting the ledger), max session 27.608 s,
all `rc=0`:

```text
$ python3 tools/session_budget.py --ledger .bench/t1111169/sessions.jsonl
kernel_sessions=9 elapsed_s=30.104 max_session_s=27.608 nonzero_rc=0
```

Proof access/exposure (§4/§7):

```text
$ python3 tools/proof_access.py status
content_read=False locked=True exposure_log=research/axis-a/proof-consultations.jsonl counts={'dirs': 7, 'files': 1393}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-*` was read, listed or used; no HOL run was performed.

Pre-commit checks (actual; receipt_lint and dashboard check on the staged
receipt/TODO/dashboard tree):

```text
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
receipt_lint_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_check_rc=0
```

As in XCII.724/XCII.725/XCII.730, the marginal-cost refresh is a separate
follow-up commit after this receipt/TODO commit:
`tools/marginal_cost.py` rewrites `research/axis-a/marginal-cost.{json,md}`
from committed `HEAD`, then `tools/marginal_cost.py --check` is re-run and the
working tree left clean.

Blob-size check over the implementation, export, receipt and TODO paths (all
below the 8,388,608-byte limit; the largest is `TODO.md`):

```text
$ { git diff --name-only 5309448e 7091a6ea; git diff --cached --name-only; } | sort -u > /tmp/t1111169_paths.txt
$ git ls-files -s -- $(cat /tmp/t1111169_paths.txt) | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn | head -20
1965325 TODO.md
67223 research/dashboard.json
53794 tools/concrete_counterexample.py
41143 research/DASHBOARD.md
32612 tools/failure_memory.py
23829 research/failure-memory/export.json
21723 research/receipts/xcii731-concrete-counterexample-failure-memory.md
13320 tests/test_failure_memory.py
11112 tests/test_concrete_counterexample.py
6399 research/failure-memory/prompt.txt
1124 research/failure-memory/README.md
```

Max blob size 1,965,325 bytes (`TODO.md`) < 8,388,608 bytes limit (the receipt size grows slightly by this appended verbatim output and remains far below the limit).

## 7. Honest limits and follow-ups

- **Bounded concrete search, not a proof.**  `no_counterexample_found` only
  means the scheduled finite boundary/carry/random/alias cases agreed; the
  result always reports `proves_correct=false`, `bounded=true`,
  `coverage_limited=true`.  No false-acceptance claim is made.  A false
  routine or false claimed specification can evade a finite search, and a
  missing input category or alias mode is not covered without saying so.
- **Supported ISA is a small ARM64 subset only.**  x86 is refused; branches,
  sub-word registers and most mnemonics are refused.  The model is not a
  verified ISA semantics and its Python implementation is not a trusted
  kernel.  Built-in tasks are a template family, not full constructor
  parameterisation.
- **Minimisation is greedy.**  Word small-value/bit-clearing and alias-mode
  simplification are bounded (`max_minimize_trials=512`); the result is not a
  global minimum, and the minimised case is re-executed before it is emitted.
- **Timing scope.**  Timings are isolated Python in-process measurements of a
  tiny built-in routine on this host; no HOL kernel session ran and no
  wall-time speedup over the kernel is claimed.
- **Failure memory is advisory.**  It exports committed store records only;
  empirical negative knowledge never excludes (`may_exclude=false` for all
  three committed entries), no exclusion authority is created, and no
  constructor or agent prompt path is modified by this item.  The leakage
  filter is a deny-list over committed protected ids/terms and path fragments,
  plus a fail-closed post-scan; it is not a general secret scanner.
- **No coverage/reserve/soundness claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=9 elapsed_s=30.104 max_session_s=27.608 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
