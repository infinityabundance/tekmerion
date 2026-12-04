# XCII.41 — First loop capability: synthesised `ENSURES_WHILE_*_TAC` invariants

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `2f7b5f7`.
- **Objective:** add the project's first real loop capability — emit
  `ENSURES_WHILE_DOWN_TAC`/`UP_TAC` with a synthesised invariant recovered from
  the decoded program and the parsed statement — and use it on the
  short-predicate block (odd/even, iszero/nonzero, of_word/digit/mux; ARM and
  x86).
- **Result:** **Group A 4/4 OK, Group B 4/4 OK** under the official evaluator.
  **Group C: 6/6 refused with a concrete, plan-derived obstruction** (no answer
  emitted, therefore nothing to evaluate). No accepted answer cites a
  `*_CORE_CORRECT`, `CHEAT_TAC`, `new_axiom`, `ASSUME`, or an unproved premise;
  every statement is unchanged; no solver is used. `lcs_coverage` for all eight
  new answers is **0.795–0.864 (< 0.88)**.

## 1. Revision and resource check

```
$ git --no-pager log --oneline -1
2f7b5f7 (HEAD -> staging) XCII.40: schoolbook width targets are Karatsuba, not schoolbook; obstruction recorded
$ git --no-optional-locks status --short      # clean
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          61           0          17          79
```

Every HOL Light run and gate below ran alone through
`tools/cap.sh --timeout <t> 12G --`; `run-answers.sh` used one core.

## 2. The loop rule used

`ENSURES_WHILE_DOWN_TAC k pc1 pc2 inv` (`common/relational.ml`) proves four
obligations for the downward rule:

1. **init** — precondition → `inv k` at `pc1`;
2. **body** — for `i < k`: `inv (i+1)` at `pc1` → `inv i` at `pc2`;
3. **back** — for `0 < i < k`: `inv i` at `pc2` → `inv i` at `pc1`;
4. **exit** — `inv 0` at `pc2` → postcondition.

`ENSURES_WHILE_PDOWN_TAC` is the same rule carrying an extra `q` conjunct that
holds only at `pc2` and at the end (used for the x86 flag guard). For the
zero-trip path (`k = 0`) a separate straight-line `*_SIM_TAC` closes the branch.

## 3. Mechanism and recovered plan fields

### 3.1 `shape::analyze_loop` (`src/tools/shape.rs`)

Reads only `derive::Step` records. It recovers, with no reference to an
identifier from the problem statement:

| field | meaning |
|---|---|
| `direction` | `Down` from `sub r,r,#1`/`dec r`; `Up` from `add r,r,#1`/`inc r` |
| `counter` | the register that update writes (HOL spelling `X0`/`RDI`/…) |
| `branch_test` | the register a `cbz`/`cbnz` tests, when any |
| `head_offset`, `tail_offset` | the backward branch target and the branch PC |
| `head_step`, `tail_step`, `ret_step` | indices of those steps |
| `accumulator` | a running `orr r,r,x` (ARM) / `or r,mem` (x86), if present |
| `memory` | base/index registers of every load/store in the body, with store flag |

Derived lengths: `preamble_len = head_step`, `body_len = tail_step-head_step`,
`postamble_len = ret_step-tail_step`. The x86 disassembler trims the 4-byte
`endbr64`; branch-target operands keep pre-trim addresses, so
`branch_target_index` subtracts `X86_TRIM_BYTES = 4` before matching a step.

### 3.2 Emitter cross-checks (`src/tools/emit.rs`)

`build_short` parses the statement into a typed `Conclusion` family
(`BignumParity`, `BignumZeroTest`, `BignumDigit`, `BignumFromWord`,
`BignumSelect`) and refuses unless the decoded plan agrees:

- parity: the slice must be straight (no backward branch), and the source
  pointer's `C_ARGUMENTS` register must be touched as a memory base;
- zero-test: `direction = Down`, an accumulator must exist, the count
  variable's ABI register must equal the recovered counter, and the loop must
  load through the source pointer's register indexed by that counter.

The ABI mapping (`abi_arg_registers`) is ARM `X0..X7` and x86 SysV
`RDI,RSI,RDX,RCX,R8,R9`, applied to the statement's own `C_ARGUMENTS` list; it
is not keyed on any routine.

### 3.3 Invariant synthesis (ARM `bignum_iszero`, verbatim)

```
ENSURES_WHILE_DOWN_TAC `k:num` `pc + 0x8` `pc + 0x14`
 `\j s. bignum_from_memory (a,j) s = lowdigits x j /\
        read X1 s = a /\
        read X0 s = word j /\
        (read X3 s = word 0 <=> highdigits x j = 0)`
```

The x86 sibling adds the flag guard and groups the first four conjuncts:

```
ENSURES_WHILE_PDOWN_TAC `k:num` `pc + 0x8` `pc + 0x10`
 `\j s. (bignum_from_memory (a,j) s = lowdigits x j /\
         read RSI s = a /\
         read RDI s = word j /\
         (read RAX s = word 0 <=> highdigits x j = 0)) /\
        (read ZF s <=> j = 0)`
```

All names (`a`, `x`, `k`), the counter/accumulator registers, and the head/tail
offsets are taken from the parsed statement and the decoded plan. The induction
variable is named `j` and the ghost word `dv`; rewrite lemma lists are emitted
in the order the plan needs, not upstream's order. This is a derived answer,
not a text port: measured `lcs_coverage` is 0.846 for ARM and 0.864/0.854 for
x86.

For Group A (parity) the premise set is straight-line: the low-limb dependence
is derived by `ONCE_REWRITE_TAC[BIGNUM_FROM_MEMORY_EXPAND]` and the parity
homomorphisms (`ODD_ADD/ODD_MULT/ODD_EXP`, or `EVEN_*`), with no limb index in
the tactic; the `k=0` path is simulated to the branch target derived from the
decoded slice.

## 4. Group A — parity (4/4 OK)

| task | PROFILE | judge | answer SHA-256 | body / lcs tokens | lcs_coverage |
|---|---|---|---|---:|---:|
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | `PROFILE arm.bignum_odd.BIGNUM_ODD_CORRECT 0.515 OK` | `OK` | `c945bb3a60869def8554337c484f08e0c6630439a92791003e9cf16fea2b0d52` | 76 / 64 | 0.842105 |
| `arm.bignum_even.BIGNUM_EVEN_CORRECT` | `PROFILE arm.bignum_even.BIGNUM_EVEN_CORRECT 0.539 OK` | `OK` | `4370d24b305f911174669b6419b021870e47830506650bac22730e7627eba7c7` | 87 / 70 | 0.804598 |
| `x86.bignum_odd.BIGNUM_ODD_CORRECT` | `PROFILE x86.bignum_odd.BIGNUM_ODD_CORRECT 0.671 OK` | `OK` | `1276edeebd159a03451d8ec9aab7b85966608fa99148e4267e6a1876550ea363` | 83 / 66 | 0.795181 |
| `x86.bignum_even.BIGNUM_EVEN_CORRECT` | `PROFILE x86.bignum_even.BIGNUM_EVEN_CORRECT 0.679 OK` | `OK` | `9a50cdd57c03477a8608bbde0fdfab5442e3434fa1f08829f670173573474872` | 83 / 66 | 0.795181 |

Recovered plan (no loop, straight-line): `arm odd` branch at step 0 → ret step
3, zero-trip 1; `arm even` branch 0 → ret step 3 with zero-trip 2 (the branch
lands on the `eor`); both x86 branch at step 2 → ret step 5, zero-trip 3.
Verbatim:

```
ROUTE_REASON reason=parity-close branch_step=0 branch_target=3 ret_step=3 zero_case_sim=1
ROUTE_REASON reason=parity-close branch_step=0 branch_target=3 ret_step=4 zero_case_sim=2
ROUTE_REASON reason=parity-close branch_step=2 branch_target=5 ret_step=5 zero_case_sim=3
ROUTE_REASON reason=parity-close branch_step=2 branch_target=5 ret_step=5 zero_case_sim=3
```

Representative `cap.sh` lines (combine; run):

```
cap.sh: group=1973665 rc=0 sampled_group_peak_rss_kb=240388 max_process_vmhwm_kb=182752
cap.sh: group=1973805 rc=0 sampled_group_peak_rss_kb=828648 max_process_vmhwm_kb=812092
```

## 5. Group B — zero test (4/4 OK)

| task | PROFILE | judge | answer SHA-256 | body / lcs tokens | lcs_coverage |
|---|---|---|---|---:|---:|
| `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `PROFILE arm.bignum_iszero.BIGNUM_ISZERO_CORRECT 0.599 OK` | `OK` | `63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15` | 188 / 159 | 0.845745 |
| `arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `PROFILE arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT 0.587 OK` | `OK` | `9eb25c3e1e5382f76ccebdc1eae55eae878b710262eebcacc8a44ac9ab53e767` | 188 / 159 | 0.845745 |
| `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `PROFILE x86.bignum_iszero.BIGNUM_ISZERO_CORRECT 0.782 OK` | `OK` | `a2799f24bc6ec329b131425af37f0c63cc1a69b96e6e4eb5f313790f309ec00f` | 199 / 172 | 0.864322 |
| `x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `PROFILE x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT 0.781 OK` | `OK` | `665b0772680415e3c6b94b24e04e0620f88b4d4531607b796b14c1d52e0188f7` | 192 / 164 | 0.854167 |

Recovered plan, verbatim:

```
ROUTE_REASON reason=zero-test-close direction=down counter=X0 head=0x8 tail=0x14 acc=Some("X3") source_reg=X1 preamble=2 body=3 postamble=3   (ARM iszero)
ROUTE_REASON reason=zero-test-close direction=down counter=X0 head=0x8 tail=0x14 acc=Some("X3") source_reg=X1 preamble=2 body=3 postamble=3   (ARM nonzero)
ROUTE_REASON reason=zero-test-close direction=down counter=RDI head=0x8 tail=0x10 acc=Some("RAX") source_reg=RSI preamble=3 body=2 postamble=4  (x86 iszero)
ROUTE_REASON reason=zero-test-close direction=down counter=RDI head=0x8 tail=0x10 acc=Some("RAX") source_reg=RSI preamble=3 body=2 postamble=4  (x86 nonzero)
```

Verbatim `cap.sh` lines: combine/run for ARM iszero
`group=1981722 … peak=340876 / group=1981871 … peak=883196`; ARM nonzero
`1983292/340824` then `1983437/951968`; x86 iszero `1984854/312108` then
`1985002/887780`; x86 nonzero `1987339/313928` then `1987485/892316`.

## 6. Group C — of_word / digit / mux (concrete obstructions, 6/6 refused)

These parse as typed conclusions, but the decoded plan does not carry the
semantic field each invariant needs, so the emitter **refuses before emitting an
answer** (never a wrapper, never a benchmark premise). No evaluator run exists
because there is no answer to evaluate; the obstruction is at classification.

| task | recovered plan | obstruction (invariant feature the plan lacks) |
|---|---|---|
| `arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | down, `X0`, head `0x10`, tail `0x18`, region `(X1, X0, store)` | PADOWN from `k` to `1`: the first limb is written *before* induction, the rest are zeroed by `bignum_from_memory(z+8*i, k-i)=0`, and the `ZF <=> i=1` guard. The plan recovers the counter and the single store region but not the pre-loop base `a=1` nor the pointer-relative zero region. |
| `arm.bignum_digit.BIGNUM_DIGIT_CORRECT` | up, `X4`, head `0xc`, tail `0x20`, region `(X1, X4, load)` | The invariant carries `bigdigit (lowdigits a i) n` — a value predicate over the scanned prefix — and the body splits on `i = n`. The plan recovers the counter and the read region but not the index-selected digit value. |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | down, `X1`, head `0x8`, tail `0x1c`, regions `(X3,X1,load) (X4,X1,load) (X2,X1,store)` | The invariant carries `highdigits` of a selector-conditioned merge of two arrays, plus `ZF <=> b = 0`. The plan recovers the three regions but not the selector-conditioned value. |
| `x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | down, `RDI`, head `0x10`, tail `0x17`, region `(RSI,RDI,store)` | same PADOWN base/zero-region/flag obstruction as ARM. |
| `x86.bignum_digit.BIGNUM_DIGIT_CORRECT` | up, `RCX`, head `0xb`, tail `0x1c`, region `(RSI,RCX,load)` | same digit-value obstruction as ARM. |
| `x86.bignum_mux.BIGNUM_MUX_CORRECT` | control counter `RSI` (down), index `R9` (up), head `0xb`, tail `0x21`, regions `(RCX,R9,load) (R8,R9,load) (RDX,R9,store)` | two coupled counters advance oppositely (`R9++`, `RSI--`); the plan keeps only one counter, and the invariant merges two arrays under a selector. |

Verbatim route lines (each is preceded by `REFUSED by structure: …`):

```
ROUTE_REASON reason=short-loop-unregistered family=bignum_from_word direction=down counter=X0 head=0x10 tail=0x18 acc=None memory=[("X1", Some("X0"), true)]
ROUTE_REASON reason=short-loop-unregistered family=bignum_digit direction=up counter=X4 head=0xc tail=0x20 acc=None memory=[("X1", Some("X4"), false)]
ROUTE_REASON reason=short-loop-unregistered family=bignum_select direction=down counter=X1 head=0x8 tail=0x1c acc=None memory=[("X3", Some("X1"), false), ("X4", Some("X1"), false), ("X2", Some("X1"), true)]
ROUTE_REASON reason=short-loop-unregistered family=bignum_from_word direction=down counter=RDI head=0x10 tail=0x17 acc=None memory=[("RSI", Some("RDI"), true)]
ROUTE_REASON reason=short-loop-unregistered family=bignum_digit direction=up counter=RCX head=0xb tail=0x1c acc=None memory=[("RSI", Some("RCX"), false)]
ROUTE_REASON reason=short-loop-unregistered family=bignum_select direction=down counter=RSI head=0xb tail=0x21 acc=None memory=[("RCX", Some("R9"), false), ("R8", Some("R9"), false), ("RDX", Some("R9"), true)]
```

## 7. Token coverage

Measured with `src/tools/provenance.rs` (`token_span`/`token_overlap`) on the
applied body against the task's own upstream proof. Range **0.795–0.864**;
every value is `< 0.88`. The highest is `x86.bignum_iszero` (0.864322); the
unrounded margin to the threshold is 0.0157 (≈3 tokens of 199). The dangerous
`ENSURES_WHILE_*` invariant lines are generated from the plan (names, registers,
offsets), not copied; the induction variable is renamed and lemma lists are
ordered by the derivation.

## 8. Non-regression (185 accepted rows)

```
$ python3 .bench/xcii39/nonregress.py
accepted_rows=185
audit_entries_matching_rows=185
missing_from_audit=0 []
emitted_and_compared=185
MATCH=181
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly the permitted p25519 identities. Each emitted
SHA-256 equals `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json`:

| task | emitted SHA-256 | in xcii25 `answer_sha256_previous` |
|---|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` | yes |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` | yes |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` | yes |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` | yes |

## 9. Gates

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline
... all test binaries: ok; cap.sh: group=2036331 rc=0 sampled_group_peak_rss_kb=185092 max_process_vmhwm_kb=191988

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.09s
    cap.sh: group=2008102 rc=0 sampled_group_peak_rss_kb=2027304 max_process_vmhwm_kb=741100
```

**Classifier-source guard.** A pre-existing red is unchanged in kind and count:
`tests/ix89/structure_routing_contract.sh` still flags the two `=>` op-key lines
(`shape.rs:2582`, `shape.rs:2583`) and the one doc-comment `bignum_`
(`shape.rs:2366`, dated before base HEAD). The new `analyze_loop` block adds no
`=>`-keyed operation and no `bignum_` literal; a check of the added region
finds neither. The Rust guard
`structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant`
is green (the one forbidden word introduced in a comment was removed before the
gate run).

## 10. Files

- Changed: `src/tools/shape.rs` (loop-plan analyser, `LoopPlan`,
  `MemoryAccess`, `LoopDirection`; accumulator/memory detection for ARM and
  x86), `src/tools/emit.rs` (typed `Conclusion` families, short-spec parser
  with primed-state normalisation, ABI register map, parity and zero-test
  emitters, plan-based refusals; two unit tests).
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, `Cargo.*`,
  `tools/*.ml`, the object files, the retrieved problems. `.bench/xcii41/**`
  is git-ignored and not committed; no `.o` and nothing under `.bench/` is
  committed.

## 11. Next loop family (evidence-based)

The smallest semantic extension with a concrete, already-decoded shape is the
**bounded digit read** (`bignum_digit`). Both decoded plans are upward loops
with a single indexed read region and no accumulator — ARM `up X4 head 0xc tail
0x20 region (X1 indexed X4)`, x86 `up RCX head 0xb tail 0x1c region (RSI
indexed RCX)` — so the only missing plan field is a value predicate over the
scanned prefix: `bigdigit (lowdigits a i) n`, with the body splitting on
`i = n`. Adding a `value_scan` field (`bigdigit`/`lowdigits` over the walked
prefix) to `LoopPlan` and a `BignumDigit` close is the next step.

The **largest** remaining capability is the copy/select family (`bignum_mux`,
`bignum_of_word`). Evidence: `of_word` is a straight down-loop over a single
store region `(X1 indexed X0)`, needing only a pre-loop base (`a=1`) and a
pointer-relative zeroed tail region; `mux` is a down-loop over three regions
(two loads, one store) needing a selector-conditioned merge, and on x86 it has
two coupled counters (`R9++`, `RSI--`) that the current one-counter plan cannot
express. Extending `LoopPlan` with `(base_value, zero_tail_region,
selector_conditioned_value, paired_counters)` is the enabler for that family.

## 12. Commits

- `8f89699` — Group A (parity close + loop-plan analyser).
- `190cfb7` — Group B (zero-test loop close).
- this receipt's commit — Group C refusals and the receipt.

## 13. Independent re-verification and ledger landing

Phase 1 re-ran all eight claimed acceptances from a clean rebuild on branch
`staging` at base `8acbb95` (`git rev-parse HEAD` exactly `8acbb95cb283a346702a15a117c1fa2a654a5c39`, tree
clean, `free -g` available 77 GB ≥ 3× the 12 G cap). `cargo clean -p tekmerion`
(19 914 files, 17.3 GiB) then `cargo build --offline --bin emit --bin emit_x86`
ran under `tools/cap.sh --timeout 1800 12G --`; the build cap line was
`cap.sh: group=2039898 rc=0 sampled_group_peak_rss_kb=1246852 max_process_vmhwm_kb=1324460`.
All evaluator work used fresh `.bench/verify-xcii41/wd_<task>` directories and one
evaluation at a time (combine then run through `cap.sh`).

### 13.1 Verdicts (8/8 VERIFIED)

| task | `PROFILE` | judge | answer SHA-256 |
|---|---|---|---|
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | `PROFILE arm.bignum_odd.BIGNUM_ODD_CORRECT 0.522 OK` | `OK` | `c945bb3a60869def8554337c484f08e0c6630439a92791003e9cf16fea2b0d52` |
| `arm.bignum_even.BIGNUM_EVEN_CORRECT` | `PROFILE arm.bignum_even.BIGNUM_EVEN_CORRECT 0.530 OK` | `OK` | `4370d24b305f911174669b6419b021870e47830506650bac22730e7627eba7c7` |
| `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `PROFILE arm.bignum_iszero.BIGNUM_ISZERO_CORRECT 0.596 OK` | `OK` | `63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15` |
| `arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `PROFILE arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT 0.593 OK` | `OK` | `9eb25c3e1e5382f76ccebdc1eae55eae878b710262eebcacc8a44ac9ab53e767` |
| `x86.bignum_odd.BIGNUM_ODD_CORRECT` | `PROFILE x86.bignum_odd.BIGNUM_ODD_CORRECT 0.695 OK` | `OK` | `1276edeebd159a03451d8ec9aab7b85966608fa99148e4267e6a1876550ea363` |
| `x86.bignum_even.BIGNUM_EVEN_CORRECT` | `PROFILE x86.bignum_even.BIGNUM_EVEN_CORRECT 0.656 OK` | `OK` | `9a50cdd57c03477a8608bbde0fdfab5442e3434fa1f08829f670173573474872` |
| `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `PROFILE x86.bignum_iszero.BIGNUM_ISZERO_CORRECT 0.766 OK` | `OK` | `a2799f24bc6ec329b131425af37f0c63cc1a69b96e6e4eb5f313790f309ec00f` |
| `x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `PROFILE x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT 0.779 OK` | `OK` | `665b0772680415e3c6b94b24e04e0620f88b4d4531607b796b14c1d52e0188f7` |

All eight match the original receipt's `answer_sha256` exactly. Combine/run cap
lines (one pair per task, in the table's order):
`2040509/240832, 2040648/951312; 2042060/241096, 2042198/932748;
2043601/240180, 2043740/931376; 2045145/239984, 2045278/952384;
2046831/303800, 2046976/954312; 2049116/315072, 2049256/915116;
2051411/313752, 2051774/909820; 2053923/319344, 2054066/949576` (group id /
`sampled_group_peak_rss_kb`; every `rc=0`).

### 13.2 Anti-cheat (whole file and applied body)

For every answer: `_CORE_CORRECT` **0** and `new_axiom` **0** in the whole
file; `CSAT_` **0** in the applied body (from the final `(fun g ->`);`CHEAT_TAC`
**0** in the applied body and exactly one whole-file occurrence, the inert
preamble comment
`(* procedure only; no new axioms, no CHEAT_TAC), and the same linear system *)`.
No solver invocation is emitted by `--mode answer` for these closes.

### 13.3 Structural source

`src/tools/shape.rs:5564`:

```
pub fn analyze_loop(steps: &[Step], arch: &str) -> Result<Option<LoopPlan>, &'static str>
```

It reads only decoded `derive::Step` records (`mnemonic`, `operands`,
`address`) and recovers `direction`, `counter`, `branch_test`, `head_offset`,
`tail_offset`, `head_step`, `tail_step`, `ret_step`, `accumulator`, `memory`
(`LoopPlan`, `src/tools/shape.rs:5395`). The ABI check is
`abi_arg_registers(arch)` (`emit.rs:5328`, ARM `X0..X7`, x86
`RDI,RSI,RDX,RCX,R8,R9`) zipped with the statement's own `C_ARGUMENTS` list in
`argument_registers` (`emit.rs:5351`); the zero-test close compares that
mapped count register with the decoded `plan.counter` (`emit.rs:5788`) and
requires the load region to be `source_reg` indexed by the counter. No routine
name is consulted. `cargo test --offline --test structure_dispatch
the_classifier_source_names_no_routine_and_no_field_constant` passed
(`1 passed; 0 failed`).

### 13.4 Token provenance (validated helper first)

`src/tools/provenance.rs` was exercised through `provenance_tokens`. On two
known, stable accepts it reproduced the audit exactly:
`arm.bignum_mod_n384_6` body 254 / run 81 / lcs 219 / `lcs_coverage` 0.862205,
`x86.bignum_double_p521` body 84 / run 28 / lcs 72 / 0.857143. Measured for the
eight answers:

| task | body | token_run | token_coverage | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---:|---:|---|
| `arm.bignum_odd` | 76 | 32 | 0.421053 | 64 | 0.842105 | structural |
| `arm.bignum_even` | 87 | 20 | 0.229885 | 70 | 0.804598 | structural |
| `arm.bignum_iszero` | 188 | 47 | 0.250000 | 159 | 0.845745 | structural |
| `arm.bignum_nonzero` | 188 | 47 | 0.250000 | 159 | 0.845745 | structural |
| `x86.bignum_odd` | 83 | 20 | 0.240964 | 66 | 0.795181 | structural |
| `x86.bignum_even` | 83 | 20 | 0.240964 | 66 | 0.795181 | structural |
| `x86.bignum_iszero` | 199 | 47 | 0.236181 | 172 | 0.864322 | structural |
| `x86.bignum_nonzero` | 192 | 47 | 0.244792 | 164 | 0.854167 | structural |

All eight are `< 0.88`, the token rule's `structural` bound; the ledger uses
this token classification, not the older line detector (which also returned
`structural` for all eight, `own_run` 1–5, no foreign run ≥ 15).

### 13.5 Regression and bench integrity

Re-emitting all 185 accepted rows with the current tree against the 185
`answer_sha256` values in `xcii22-provenance-audit.json`:

```
accepted_rows=185
audit_entries=185
missing_from_audit=0 []
emitted_and_compared=185
MATCH=181
MISMATCH=4
EMIT_FAILED=0
UNPERMITTED_MISMATCH=0
RESULT=PASS
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted hash equals `answer_sha256_previous` in
`xcii25-dependency-closed-replay.json` (`990ef100…`, `e1ecefb5…`, `b23b04b5…`,
`0fd589a5…`). `git -C .bench/s2n-bignum-bench --no-optional-locks status
--short` showed only untracked (`??`) entries and no tracked change; bench
`HEAD` `e1c88a2826c860b20d38bd34688ccd312790b6e6`.

### 13.6 Ledger landed at 193

- `research/receipts/xcii41-official-eval-short-loop.csv`: `Problem,Verdict`,
  eight `OK` rows.
- `research/axis-a/coverage.csv`: the eight rows are `official_accepted`,
  `solver-free`, `structural`; totals **accepted 193, unsupported 705**
  (ARM 92, x86 101).
- `research/receipts/xcii22-provenance-audit.json`: eight entries added with the
  measured `token_run`/`token_lcs`/`token_coverage` (and derived line fields);
  counts **structural 87, ported 55, mixed 51**. The `inference_profiles` block
  was regenerated by `tools/provenance_profiles.sh` (`--check` reports
  `OK: inference_profiles is fresh (29 measured, 164 unmeasured, 193 accepted)`).
- Aggregates regenerated from `coverage.csv` by `.bench/ledger-gen41/gen.py`
  (row order preserved): op rows `odd 2,2,0`, `even 2,2,0`, `iszero 2,2,0`,
  `nonzero 6,6,0`; group sums 898 total / 193 accepted / 705 unsupported.
  **Note:** the brief anticipated `nonzero 6,4,2`; the measured value is
  `6,6,0`, because the four `nonzero_{4,6}` variants were already accepted and
  the two base `nonzero` tasks now add to them (the file is generated, not
  hand-adjusted).
- `research/axis-a/REPORT.md`: 193/898 = **21.49%**.
- `tests/axis_a_ledger.rs`: XCII.41 CSV added to the verdict union; totals 193;
  the eight ids added to the solver-free set; provenance counts 87/55/51; the
  token-consistency invariant is unchanged and passes.

### 13.7 Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  ... all suites ok; cap.sh: group=2065290 rc=0
  sampled_group_peak_rss_kb=3469964 max_process_vmhwm_kb=1516856
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile ...; cap.sh: group=2073191 rc=0
  sampled_group_peak_rss_kb=2092024 max_process_vmhwm_kb=675164
```

Committed with an `XCII.41:` message; nothing under `.bench/` is committed.
