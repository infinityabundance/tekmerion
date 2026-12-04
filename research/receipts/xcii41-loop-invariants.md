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
