# T11.138 — generic paired binary-atom inference (production wire + live validation)

- **Task:** T11.138.2 follow-up (smallest missing general inference; concrete
  paired-carry rule from the reviewer's mentorship ask; offline dump tests and
  live `dev_real_p384` / `tomont_p384` validation).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`; base HEAD
  `65a5943f`. Edits are left in the working tree; **nothing was committed or
  pushed**.
- **Date:** 2026-12-24.
- **Scope:** `tools/bridge_fwd_mont.ml` (production bridge inference),
  `src/tools/branch_explain.rs` + `src/bin/branch_elim.rs` (offline Rust
  mirror `--mode paired`), `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/t11_138_paired_carry_inference.rs`, fixture
  `tests/fixtures/t11_138/root_new_dump.txt`, `TODO.md`, `README.md`,
  `CHANGELOG.md`, `research/todo-index.{json,md}`, this receipt and
  `research/receipts/t11_138_paired_measurements/`. No dependency was added.
  No protected/sealed path was read, named or spent; the live development run
  used the development query/manifest copies under `.bench/t11_138_exp/` and
  the public development corpus. No Python was invoked (no `python`,
  `python3`, `pytest`, `pip`, `venv`, or Python script/hook).
- **Process notes (reported, not hidden):**
  1. The first live `dev_real_p384` attempt omitted `--emit` and therefore
     defaulted to the stale `target/release/emit`; it failed at OCaml compile
     with a bridge parse error (`File "sealed.ml", line 14094 ... Parse error:
     'end' expected after [expr]`), which was a misplaced parenthesis/`end`
     around the new `solve_residual` call. The parenthesis was fixed and the
     successful run used `--emit target/debug/emit`.
  2. Once two `tools/cap.sh` invocations were issued in the same message; the
     heavy-session lock refused the second before launch
     (`cap.sh: heavy-session lock busy ... refusing to launch`). No two heavy
     runs ran concurrently; every completed run was one at a time.

## 1. Intake and the case that applies

From the mentorship asks and `TODO.md` (T11.137.2/.6/.8, T11.138.2/.3):
the root residual's 12 binary carry atoms are six pairs with exactly one
carry equal to 1 (`s48+s37=1`, `s78+s67=1`, `s108+s97=1`, `s138+s127=1`,
`s168+s157=1`, `s198+s187=1`). Bounds propagation refutes `(0,0)` and `(1,1)`
for each pair and leaves sum 1; adding the six facts makes the residual zero
modulo p. This is the "rules sufficient but not propagated / equivalent
contradictions rediscovered" case, not a missing arithmetic axiom: the
bounds and rows already imply the pair facts, and the engine was refusing at
`fwd_split_limit=4` without extracting them.

Learned restrictions are derived only from input rows and 0/1 bounds, with
one **kernel** contradiction proof per excluded assignment (using the
existing `fwd_cert_interval_contradiction` interval-plan replay) and a binary
case-analysis proof of the shared sum. Every derived row keeps the
hypotheses of the rows/bounds it used; a branch-local assumption never
becomes unconditional (the selftest explicitly checks that a fact derived
from `ASSUME`d inputs is not closed/unconditional). `carry_s48` is used only
as a witness/metric, not as a target: no atom name, modulus literal, routine
or target appears in the rule.

## 2. Production implementation (OCaml, `tools/bridge_fwd_mont.ml`)

Added in the `FWD_WORD_STANDALONE` block, wired into `solve_residual` before
any split:

- `fwd_pair_infer_rows rows tbl residual modulus bad_atoms`:
  1. orders candidate leftover 0/1 bad atoms by bound width widest first,
     unbounded treated as widest (`fwd_pair_order_atoms`);
  2. uses the unit-eliminated residual retained when modular reduction does
     not close and computes the bad atoms from it;
  3. groups leftover 0/1 atoms by their residual coefficient modulo the
     modulus (`fwd_mod_norm`);
  4. for each group of 1..4 atoms enumerates every 0/1 assignment, calls
     `fwd_pair_refute_assignment` (exact integer interval plan with earlier
     pinned values in the table and one kernel contradiction theorem per
     excluded assignment, returning a curried implication to `F` whose
     hypotheses are only the rows/bounds used);
  5. if non-empty survivors all share the same sum, calls
     `fwd_pair_prove_shared_sum`, which builds `sum(group) = sum` by
     `FWD_INT_BINARY_CASES` / `DISJ_CASES` over the certified 0/1 bounds:
     assignments with the shared sum prove the goal by guarded arithmetic;
     excluded assignments discharge their own contradiction proofs;
  6. returns the derived equality rows (deduplicated proportionally against
     existing/derived forms), with group/count caps (`max_group=4`,
     `max_groups=16`, `max_derived=16`). Any failure returns no rows
     (fail-closed).
- In `solve_residual` the derived rows are appended to `rows_acc` and
  `solve_residual` is called again before the root dump/split block; split
  only happens if pair inference added nothing. `fwd_split_limit = 4` is
  unchanged and remains fail-closed.
- No target/modulus literal/atom-name/routine special case was added.

## 3. Offline Rust mirror and tests

Added `EliminationMode::PairedCarry` (`--mode paired|paired_carry`) in
`src/tools/branch_explain.rs` / `src/bin/branch_elim.rs`. It uses the same
generic steps (bound-width order, residual-coefficient-mod-p grouping,
groups of ≤4, exact BigInt/rational integer interval propagation
`propagate_bounds` with pinned 0/1 values, shared-sum row) and then calls
the existing exact `modular_closure_solve` with certificate verification.
The new fixture `tests/fixtures/t11_138/root_new_dump.txt` is a byte copy of
`research/receipts/t11_138_measurements/root_new_dump.txt` (55,699 B, sha256
`f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428`).

### 3.1 New root dump (12 residual binary atoms in 6 coefficient-mod-p pairs)

Command:

```text
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode paired tests/fixtures/t11_138/root_new_dump.txt
```

Verbatim wrapper line:

```text
cap.sh: preflight memory available_gb=72 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=3974505 rc=0 sampled_group_peak_rss_kb=6412 max_process_vmhwm_kb=6412 elapsed_s=4.154
```

Selected verbatim fields from
`research/receipts/t11_138_paired_measurements/paired_new_root_dump.json`:

```text
"facts_derived": 6
"groups": 6
"groups_checked": 6
"rows_before": 278
"rows_added": 6
"rows_after": 284
"closed": true
"status": "closed_by_exact_modular_row_combination"
"multiplier_count": 6
"all_ok": true
"met": true
```

Each of the six facts has `group_size=2`, `shared_sum=1`,
`excluded_assignments` `(0,0)` and `(1,1)`, `surviving_assignments` `(1,0)`
and `(0,1)`, row terms coefficient `1` on the two atoms and constant `-1`.
The six pairs (atom ids / names) are:
`(7 carry_s108, 114 carry_s97)`, `(21 carry_s127, 27 carry_s138)`,
`(39 carry_s157, 45 carry_s168)`, `(57 carry_s187, 64 carry_s198)`,
`(75 carry_s37, 81 carry_s48)`, `(93 carry_s67, 100 carry_s78)`.
Exact emitted multipliers (row ids 278..283, the six fact rows):

```text
2135987036418233318804808348297974416088651824397828586421205484012254224667361829998855886733312
115792089264276142090721624801893421303298994787994962092745248076792575557632
6277101736848182401166692341332123086322820870600132657152
340282367000166625977638945021017194497
-9173994461824299010522373498813326057016707842064142870855392903561812018905262760116949630663922240454656
9173994463960286045945960344914353210268193903949874639858587114603954053946115986052349938380903517519873
```

The test independently reconstructs the 278 dump rows plus 6 emitted fact
rows and recomputes `residual - sum(multiplier_i * row_i)` with exact
`BigRat`, requiring integer multipliers, valid row ids and divisibility of
every coefficient and the constant by the candidate modulus p; all checks
pass (the modular remainder is zero; the exact difference may contain
p-multiple terms and is reported transparently).

### 3.2 Older root dump (2 residual binary atoms forced to 0)

```text
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode paired tests/fixtures/t11_137_2/root_dump.txt
cap.sh: preflight memory available_gb=71 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=3974388 rc=0 sampled_group_peak_rss_kb=6064 max_process_vmhwm_kb=6064 elapsed_s=0.751
```

Selected verbatim fields
(`paired_old_root_dump.json`):

```text
"facts_derived": 2
"rows_before": 262
"rows_added": 2
"rows_after": 264
"group_size": 1, "shared_sum": 0   (both facts)
"closed": true
"status": "closed_by_exact_modular_row_combination"
"multiplier_count": 2
"all_ok": true
"met": true
```

Each singleton fact has excluded assignment `[1]`, surviving assignment
`[0]` and row `atom = 0`; the independent certificate verifier passes for
the 262 dump rows + 2 fact rows.

### 3.3 Synthetic behavioural test and refusal-dump mirror

`tests/t11_138_paired_carry_inference.rs` includes a synthetic dump with
arbitrary atom names (`&(zz_x)`, `&(qq_y)`, `&(mm_u)`, `&(nn_v)`), modulus
candidate 5 and rows `x+u=1`, `y+v=1`, `u+v=1`: the rule derives `x+y=1`,
the exact modular closure verifies, and a free-binary control derives 0
facts and keeps `met=false`. A source-scan test asserts no carry/atom/modulus
literal or routine name appears in `branch_explain.rs`.

On the later live refusal dump
(`research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt`,
header `n_atoms=297 n_rows=315 n_bounds=594 bad=8 split=6 forced=45
tag=split_refuse`), `--mode paired` reports:

```text
"facts_derived": 0
"groups": 4
"closed": false
"status": "not_in_row_span_mod_candidate_modulus"
"remainder_nonzero_count": 15
"met": false
```

The six binary bad atoms there (`carry_s78`, `carry_s67`, `carry_s77`,
`carry_s65`, `carry_s35`, `carry_s34`) have **different** residual
coefficients modulo p (groups of sizes 1, 1, 3, 1), so the specified
coefficient-mod-p grouping produces no shared-sum fact; this is the exact
next obstruction, not a failure of the implemented rule on its specified
input shape.

## 4. Kernel selftest and Rust regression tests

OCaml bridge selftest (verbatim line):

```text
$ tests/bridge_fwd_cert_selftest.sh
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=406 failures=0)
```

The new selftest cases verify: excluded `(0,0)` assignment yields a kernel
implication with stamps in `[1,2,3]` and hypotheses drawn only from inputs;
the feasible `(0,1)` assignment is not refuted; the paired group derives
`x+y=1` with form `x+y-1` and non-empty hypotheses (not unconditional); a
singleton group derives `u=0`; unconstrained binary atoms derive nothing;
bound-width ordering puts unbounded atoms widest first then descending finite
width.

Rust tests (`tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline
--test t11_138_paired_carry_inference --test t11_137_2_modular_closure_solve
--test t11_127_branch53_elimination --test t11_134_14_branch_elim
--test t11_137_2_synthetic_bounds`), verbatim result lines:

```text
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.87s
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.78s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.53s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.74s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.78s
```

The four new `t11_138_paired_carry_inference` tests are:
`t11_138_new_root_dump_matches_receipt_and_derives_six_pair_facts`,
`t11_138_old_root_dump_forces_both_residual_atoms_to_zero`,
`t11_138_paired_inference_is_behavioural_with_arbitrary_names`,
`t11_138_paired_inference_has_no_name_or_literal_special_cases`.

## 5. Live engine validation (unchanged specifications/caps)

### 5.1 Private witness `dev_real_p384` — kernel-checked

`free -g` before run (`dev_free_before.txt`): 71 GiB available. Command
(4G outer cap, 2G inner, timeout 900, native diagnosis):

```bash
tools/cap.sh --timeout 900 4G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_138_paired/dev_real_p384_b --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_138_paired/dev_real_p384_b.json
```

Verbatim output (`dev_real_p384.out`):

```text
cap.sh: preflight memory available_gb=71 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_138_paired/dev_real_p384_b.json
tomont_memory_diagnosis: peak_marker=bridge:before_cert rss_kb=239492 gc_live_words=14762744 gc_heap_words=16128401 unique_nodes=2207 total_nodes=4336 sharing_ratio=1.964658
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=4024600 rc=0 sampled_group_peak_rss_kb=401204 max_process_vmhwm_kb=308784 elapsed_s=202.845
```

Verdict (verbatim):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Inner cgroup line: `memory.peak_bytes=379944960` (371,040 KB),
`memory.events.oom=0`, `oom_kill=0`.

### 5.2 Development `tomont_p384` — advanced, then refused later (no verdict)

`free -g` before run (`tomont_free_before.txt`): 72 GiB available. Command
(8G cap, 3000 s wrapper, 2800/2850 inner/outer, development copies under
`.bench/t11_138_exp/`):

```bash
tools/cap.sh --timeout 3000 8G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_138_exp/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_138_paired/tomont_p384 --full-gc off --trace --skip-decoded \
  --objects 0 --top-relations 1 --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --out .bench/t11_138_paired/tomont_p384.json
```

Verbatim output (`tomont_p384.out`):

```text
cap.sh: preflight memory available_gb=72 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=4573 out=.bench/t11_138_paired/tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=934968 gc_live_words=67289375 gc_heap_words=75919613 unique_nodes=12946 total_nodes=24371 sharing_ratio=1.882512
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=2 split_nodes=0 max_binary_atoms_per_branch=19
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=4043159 rc=1 sampled_group_peak_rss_kb=985300 max_process_vmhwm_kb=935148 elapsed_s=542.226
```

Exact refusal line from the capture transcript:

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 6 residual binary atoms (limit 4)")
```

Inner cgroup line: `memory.peak_bytes=990937088` (967,712 KB),
`memory.max=8589934592`, `memory.events.max=0`, `oom=0`, `oom_kill=0`.
The refusal dump is committed under
`research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt`
(header above); 2 of 3 outer branches are kernel-complete and the remaining
branch fails closed at the split limit. **This is an exact refusal, not a
demonstration of mathematical infeasibility.** Relative to the T11.138
baseline comparison's new revision (`1 outer / 0 completions / 0 split /
max 12 binary atoms`, 141.0 s refusal), the paired rule removed the root
refusal and completed 2 branches, at the cost of 542.2 s and ~0.94 GB peak
VmHWM.

## 6. Exact remaining blocker and next inference

The remaining live refusal is at a later branch whose residual has 6 binary
bad atoms in coefficient-mod-p groups of sizes 1, 1, 3, 1, while the 0/1
bounds propagation itself can still derive cross-residue restrictions
(offline check: pair `carry_s78`/`carry_s67` is exactly-one, and other pairs
have one excluded assignment because their residues differ). Adding only
`carry_s78+carry_s67=1` to that offline dump reduces the modular remainder
from 15 entries to 1 (atom 245 `&(val (word_and (word 4294967295) sum_s37))`)
but does not close; the branch also has non-binary bad atoms
`&(val a_3)` and `&(val (word_sub (word 0) sum_s81))`. The next missing
general inference is therefore either (a) testing shared-sum / implication
groups across distinct residual residues (not only equal-residue groups) or
(b) handling the non-binary leftover word/value atoms together with the
remaining binary group. That is outside the reviewer's specified
coefficient-mod-p paired rule and is recorded as the next blocker, not
implemented here.

## 7. Final checks and changed files

```text
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99685 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
```

Changed/added files (working tree, uncommitted):

- `tools/bridge_fwd_mont.ml` — generic paired inference helper + `solve_residual` wiring.
- `src/tools/branch_explain.rs`, `src/bin/branch_elim.rs` — offline `--mode paired` mirror.
- `tests/bridge_fwd_cert_selftest_driver.ml` — synthetic kernel selftests.
- `tests/t11_138_paired_carry_inference.rs`, `tests/fixtures/t11_138/root_new_dump.txt` — offline tests/fixture.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}` — progress/docs/index.
- `research/receipts/t11_138_paired_carry_inference.md` and `research/receipts/t11_138_paired_measurements/`.

Evidence measurements copied under
`research/receipts/t11_138_paired_measurements/`: `paired_new_root_dump.json`,
`paired_old_root_dump.json`, `paired_tomont_refusal_dump.json`, `selftest.out`,
`rust_tests.out`, `dev_real_p384.out`, `tomont_p384.out`,
`dev_free_before.txt`, `tomont_free_before.txt`,
`tomont_p384_refusal_dump.txt` (all < 8 MB).
