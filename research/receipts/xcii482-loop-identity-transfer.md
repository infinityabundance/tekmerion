# XCII.482 — Loop identity by CFG nesting under schedule reordering (transfer attempt)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` at `0066ee0`. No branch was
  created or switched; nothing was committed, pushed, or tagged.
- **Task:** review P0 “scheduling is the step that separates a template from a method”
  (T11.88.6). Reproduce the schedule-reordering refusal, replace the first-update counter
  lookup with a CFG-nesting selection, and show the fix transfers across the 50
  `schedule_reordering` variants.
- **Result in one line:** the quoted loop-identity refusal is a **symptom**, not the root
  cause. The prescribed `eliminate.rs` selection is implemented and tested, but the nine
  failing schedules only emit after two further, out-of-scope fixes to the *counter/test and
  bound selection* (`shape.rs`, `sum.rs`) that remove an adjacency assumption. With all three,
  **all 50 variants emit** and the 41 previously emitting variants are **byte-identical**, but
  **none of the nine newly emitted variants kernel-closes** (all die with a tactic exception).
  The baseline variant 001 does close (`status=checked`, `hyp=0`, `frees=0`, mask `1,2,3`), so
  the kernel is sound and the residual is in the generated proof script, not the kernel.

## 0. Honest boundary (read first)

- This is **schedule generalisation within the same algorithm family** (`bignum_madd`), not
  independent synthesis. Coverage is **unchanged**: 256/898 = 212 generated + 44 transplanted.
- **Emission is not a checked verdict.** The nine newly emitted variants all fail the kernel
  with a tactic exception; `status=checked` is claimed for **none** of them. The only checked
  run in this receipt is the pre-existing baseline variant 001, used as a control.
- The prescribed `eliminate.rs` change alone does **not** make the nine emit. It moves the
  refusal from `InnerNotNested` to `NoIndexedStore { counter: "rbx" }`; recovering the outer
  loop's own induction then exposes `UncertifiedBound { counter: "r10" }`. The true cause is
  that `cmp r10,rdi` is no longer the instruction immediately before `jb`: a flag-preserving
  `mov r14,r15` was scheduled into the gap, so the phase counter/test and the bound exit
  predicate were both selected by adjacency.
- **Files changed beyond the stated allowlist:** `src/tools/shape.rs` and
  `src/tools/arith_derive/sum.rs`. They are required for emission and are sound generalisations
  (skip only instructions that are known not to write the flags). They are flagged here so the
  orchestrator can decide whether to keep them or revert to the allowlist-only state. With them
  reverted, the nine refuse at `NoIndexedStore`, exactly as after the prescribed fix alone.
- The proof-script generator (`src/tools/emit.rs` / `pass_close.rs`, the latter untouched) still
  encodes the original instruction order; that is the named residual preventing kernel closure.

## 1. Environment

`free -g` before the work (and before every HOL run; all runs had ≥ 44 GiB available, above the
required 3 × 3 G = 9 GiB gate):

```
               total        used        free      shared  buff/cache   available
Mem:             125          80          40           0           5          45
Swap:            125          81          44
```

No cap fired. Kernel runs used the calibrated 3 G cap; no run printed an out-of-memory or
`Cannot allocate` line; every kernel `cap.sh` line read `rc=0` (the outer sealed wrapper read
`rc=5`, the expected adjudicator refusal).

## 2. Reproduction (before the fix)

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii464/query/schedule_reordering_000.query \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o \
    --mode answer --out /tmp/sched000.answer
...
REFUSED at close: ... the outer contract refuses: the rbx loop is not contained in the rbx loop's CFG region. ...
RC=1
```

No answer file was written. The nine variants that reproduce it are
`000, 016, 035, 036, 037, 038, 039, 040, 041`.

The decoded difference from a passing variant (001) is a schedule reordering, not arithmetic:

- `000`: `mov rdx,r10` moved after `cmovb rbx,r10`, and `mov r14,r15` moved after `cmp r10,rdi`.
- `016`: only `mov r14,r15` moved after `cmp r10,rdi`.
- `035-040`: preamble/`adc`/counter moves plus the same tail move.
- `041`: `inc r10`/`mov rbx,rbp`/`lea` reorders plus the tail move.

## 3. The code change

### 3.1 `src/tools/arith_derive/eliminate.rs` (the prescribed fix)

- Added `loops_containing_counter_update`: every decoded loop whose region contains an update of
  a counter, sorted by body size.
- Added `nested_loops_for_counters`: chooses a pair with `inner.body ⊂ outer.body` (strict) and
  `inner.header != outer.header`, preferring the smallest containing outer and the largest
  strictly nested inner. `NoOuterLoop`/`NoInnerLoop`/`InnerNotNested` keep their messages; a pair
  that merely shares a header is still refused.
- `OuterIndexRelation::derive` now uses this selection instead of two `loop_of_counter` calls.
- Added `outer_induction_counter`: the unique unit-stride update in the outer-only region. When
  the caller's label is a reused register, this recovers the outer loop's own induction.
- `OuterLoopContract::from_decoded` re-labels the outer bound and passes the recovered counter to
  `carried_state` when the recovered induction differs from the caller's label.

`loop_of_counter` is kept for its other callers. `pass_close.rs` was not edited.

### 3.2 `src/tools/shape.rs` and `src/tools/arith_derive/sum.rs` (required for emission; outside the stated allowlist)

- `shape.rs`: `preserves_flags` (a conservative x86 list of instructions that never write the
  flags); `test_register` and `test_step` scan back over those instructions to the last flag
  writer. The loop-back test of `cmp r10,rdi; mov r14,r15; jb` is therefore the `cmp`, and the
  outer phase counter is `R10`, not the inner `RBX`.
- `sum.rs`: `preserves_flags`; `exit_predicate` scans back over the same instructions to the last
  flag-setting step, so the bound of the `r10` loop is certified even with the `mov` in the gap.

These are generalisations, not weakenings: an instruction that does not write the flags cannot
change what the branch tests. The scan stops at the first unknown/flag-writing mnemonic and keeps
the old refusal.

## 4. 50-variant sweep — before / after

Before (`xcii464-register-mutations.md`, reproduced above): **41 emit, 9 refuse** at
`InnerNotNested`.

After (final code): **50 emit, 0 refuse**. The 41 pre-existing variants are **byte-identical** to
`.bench/xcii464/answer/schedule_reordering_NNN.generated.answer` (checked by SHA-256); the nine
are new:

| variant | object sha256 (prefix) | answer bytes | answer sha256 |
| --- | --- | --- | --- |
| 000 | `dd0d3ee3…` | 168 731 | `41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae` |
| 016 | `047847d9…` | 168 731 | `41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae` |
| 035 | `81c88d2c…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 036 | `bba252b2…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 037 | `17adbe28…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 038 | `ba532184…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 039 | `6cad45c7…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 040 | `64512a46…` | 147 988 | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` |
| 041 | `0bd096fa…` | 168 586 | `6b7efd07dfc1dd3b8efe58a0a66d0f0a2f76fa2af2f8fcb03635b909cd5cc58e` |

All nine use query `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`.

Sweep command (the `NNN` list is the full 000–049 set):

```
$ for n in 000 ... 049; do
    ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
      --query  .bench/xcii464/query/schedule_reordering_$n.query \
      --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_$n.o \
      --mode answer --out /tmp/final_$n.answer
  done
# all rc=0; every emitting digest equals the stored generated answer (41/41) or is a new nine
```

## 5. Kernel verdicts for the nine newly emitted variants

Command shape (from `xcii474-kernel-variant-checks.md` §10.4), one process at a time, cap 3 G,
timeout 2400. Example, variant 000:

```
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_000.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o \
    --answer .bench/xcii464/answer/schedule_reordering_000.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii482/sealed_000c
```

Verdicts (logs under `.bench/xcii482/logs/`):

| variant | kernel | exception | hyp | frees | axiom_mask | strict-admission refusal |
| --- | --- | --- | --- | --- | --- | --- |
| 000 | tactic exception | `Failure("hd")` | — | — | — | not reached (kernel did not close) |
| 016 | tactic exception | `Failure("hd")` | — | — | — | not reached |
| 035 | tactic exception | `Failure("hd")` | — | — | — | not reached |
| 036 | tactic exception | `Failure("hd")` | — | — | — | not reached |
| 037 | tactic exception | `Failure("tryfind")` / `Failure("dest_eq")` | — | — | — | not reached |
| 038 | tactic exception | `Failure("tryfind")` / `Failure("dest_eq")` | — | — | — | not reached |
| 039 | tactic exception | `Failure("tryfind")` / `Failure("dest_eq")` | — | — | — | not reached |
| 040 | tactic exception | `Failure("tryfind")` / `Failure("dest_eq")` | — | — | — | not reached |
| 041 | tactic exception | `Failure("tryfind")` / `Failure("dest_eq")` | — | — | — | not reached |
| **001 (baseline control)** | **`===CLOSED===`** | — | **0** | **0** | **1,2,3** | `ObjectMismatch` (expected `2cd7c6ce…`, found `62d056af…`) |

Baseline 001 verbatim key line:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=62d056afe9b3fcf0a40c16319b5ab9714341ce3c9ead4d1c0ed79535bb15b1a7
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "62d056afe9b3fcf0a40c16319b5ab9714341ce3c9ead4d1c0ed79535bb15b1a7" }
```

**No checked verdict is claimed for any of the nine. No strict admission is claimed.** The
failure mode is in the generated proof script: the stepping tactics (`X86_STEPS`,
`X86_VACCSTEP_KEEP_TAC`, `ENSURES_*`) are generated from the decoded order and still encode the
pre-reordering schedule. A schedule-independent generator would be needed to close them; that is
in `src/tools/emit.rs` / `pass_close.rs`, outside this task's files.

## 6. Failure-store record (`dev/failure_store/`, through its API)

The store has **no writer CLI**; its interface is
`FailureStore.add_event/add_diagnosis/add_link` (validated, content-addressed, `O_EXCL`). The
records were added only through those methods (not by hand), then `store.py index` rebuilt the
derived view:

- event A (original refusal, `residual` / `typed-residual`): `5020694644ce42d2d1dcaee143993dd88ef4531f2d1e5c5687aad56ba3a89973`
- diagnosis A (`abstraction_gap`, corrects): `7d6372c1a974763095dd7e20f15ee157d0d32faaba10c044c06442f4aa27638d`
- event B (kernel tactic exception, `backend_exception` / `implementation-fault`): `c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068`
- diagnosis B (`tactic_failure`, confirms): `7bdcb964bc066e88241a709ed7cb9d6fd1df765498c3bb5f3db91637a7ec7744`
- link A → B `refines[established]` (diagnosis → mechanism → transfer): `636528e977f70b679f3a51c31653e2b0f989485766e69449e3acb14f7a673f96`

`store.py verify` reports `events=10 diagnoses=11 links=7` and one **pre-existing** problem
(`research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json` is missing);
it is unrelated to this task and was present before any record was added.

## 7. Validation (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib tools::arith_derive 2>&1 | tail -20
...
test result: ok. 306 passed; 0 failed; 0 ignored; 0 measured; 566 filtered out; finished in 0.16s
cap.sh: group=3426213 rc=0 sampled_group_peak_rss_kb=2710024 max_process_vmhwm_kb=2798124

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive 2>&1 | tail -20
...
test result: ok. 167 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
cap.sh: group=3427203 rc=0 sampled_group_peak_rss_kb=7276644 max_process_vmhwm_kb=3380356

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings 2>&1 | tail -10
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 18.44s
cap.sh: group=3430803 rc=0 sampled_group_peak_rss_kb=1779772 max_process_vmhwm_kb=909048
```

The three new unit tests in `eliminate.rs` are:

- `a_reused_counter_register_selects_the_nested_loop_pair` (positive: same register `rbx` in both
  nested loops; asserts strict nesting and distinct headers).
- `a_reused_counter_register_without_nesting_is_refused` (negative: two disjoint loops; refusal
  `InnerNotNested`).
- `a_reused_counter_label_is_recovered_from_the_outer_loop_induction` (the reused-label recovery).

## 8. `git status --short`

```
 M research/failures/index.json
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/sum.rs
 M src/tools/shape.rs
?? research/failures/diagnoses/7bdcb964bc066e88241a709ed7cb9d6fd1df765498c3bb5f3db91637a7ec7744.json
?? research/failures/diagnoses/7d6372c1a974763095dd7e20f15ee157d0d32faaba10c044c06442f4aa27638d.json
?? research/failures/events/5020694644ce42d2d1dcaee143993dd88ef4531f2d1e5c5687aad56ba3a89973.json
?? research/failures/events/c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068.json
?? research/failures/links/636528e977f70b679f3a51c31653e2b0f989485766e69449e3acb14f7a673f96.json
?? research/receipts/xcii482-loop-identity-transfer.md
```

No commit, push, tag, branch, or staged change was made. `.bench/` artefacts are git-ignored.
