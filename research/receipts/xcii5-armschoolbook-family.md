# TCII.5 — the ARM schoolbook family: product route, entry-aware stepping, five official verdicts

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `6a899c8` (working tree modified, not committed)
- **Scope:** the five remaining ARM `_alt` fastmul objects named in
  `research/axis-a/coverage.csv`, plus the already-`OK` `sqr_4_8_alt` as the
  entry-zero control.
- **Result:** all five target tasks are **officially `OK`** under the unmodified
  evaluator and the original problem statements:

  | task | shape class | emitted | official verdict | wall (PROFILE) |
  |---|---|---|---|---|
  | `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | `Schoolbook` | yes | **OK** | 2.621 s |
  | `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | `Schoolbook` | yes | **OK** | 7.429 s |
  | `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | `Schoolbook` | yes | **OK** | 14.292 s |
  | `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | `Schoolbook` | yes | **OK** | 18.914 s |
  | `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | `Schoolbook` | yes | **OK** | 48.948 s |

  The already-published `arm.bignum_sqr_4_8_alt` answer is **byte identical**
  (`cc9ce3ae…`) and its verdict is unchanged. No new HOL lemma was needed;
  `tools/bridge_mul.ml` was not modified.

## 1. Object shapes (read before designing)

Each object was disassembled with `llvm-objdump -d --no-show-raw-insn` and
classified from the decoded slice only by the existing
`shape::classify_mul` (unchanged). Mnemonic counts:

```
bignum_mul_4_8_alt : 16 mul, 16 umulh, 17 adcs, 7 adds, 7 adc, 4 ldp, 4 stp
bignum_sqr_6_12_alt: 21 mul, 21 umulh, 36 adcs, 6 adds, 5 adc, 3 ldp, 6 stp, 1 cset
bignum_mul_6_12_alt: 36 mul, 36 umulh, 49 adcs, 11 adds, 6 adc, 6 ldp, 6 stp, 5 cset
bignum_sqr_8_16_alt: 36 mul, 36 umulh, 58 adcs, 12 adds, 8 adc, 4 ldp, 8 stp, 4 cset
bignum_mul_8_16_alt: 64 mul, 64 umulh, 97 adcs, 15 adds, 8 adc, 8 ldp, 8 stp, 7 cset
```

A grep for `umull|smull|smulh|madd|msub|subs|sbcs|sbc|csetm|csel|csinc|csinv|csneg|eor|,
(lsl|lsr|asr|ror)` over all five returned **no matches** (exit 1). All five are
64x64 `mul`/`umulh` column sums, `adds/adcs/adc` accumulation, `cset` carry
capture, load/store and `ret`. `classify_mul` returns `Schoolbook` for each; the
non-`alt` siblings (`sqr_4_8`, `mul_4_8`, `sqr_6_12`, `mul_6_12`, `sqr_8_16`,
`mul_8_16`) all carry `umull`/`subs`/`sbcs`/`csetm`/`eor` and are refused with a
named reason (tested, §5).

## 2. The product accumulation set (derived, not copied)

For `A = Σ a_i B^i`, `C = Σ c_j B^j`:

```
A*C = Σ_i a_i c_i B^(2i)                    (diagonal, once)
    + Σ_{i<j} (a_i c_j + a_j c_i) B^(i+j)   (off-diagonal, both orderings)
```

A **square** computes the off-diagonal window once and *doubles it* with
`adds/adcs` self-adds, so the human accumulator set can omit nothing (each
`mul/umulh` appears once in the instruction stream). A **product** has no
doubling: the machine emits `a_i c_j` and `a_j c_i` as two distinct `mul/umulh`
instructions, and `a_i c_i` once. Therefore **every** `mul`/`umulh` index is
load-bearing, and every `adds/adcs/adc` step that carries a column must be
accumulating or `DECARRY_RULE` cannot relate it. The set is

```
schoolbook_accumulate(steps) = derive_accumulate(steps)
                             ∪ { i : mnemonic(i) ∈ {mul, umulh, adds, adcs, adc} }
```

On the entry-zero `4_8` square this union is exactly the 42 arithmetic steps the
object executes, which is why its answer is unchanged. It contains no limb
count, radix or task id.

## 3. Entry-aware stepping (the second, necessary generalisation)

`4_8_alt` enters at `pc+0`; the other four enter after an ABI prologue and the
queried postcondition stops before the epilogue:

| object | entry | stop | executed steps `(stop-entry)/4` | decoded instructions |
|---|---|---|---|---|
| `sqr_4_8_alt` | `0x0` | `0xc4` | 49 | 50 |
| `mul_4_8_alt` | `0x0` | `0x11c` | 71 | 72 |
| `sqr_6_12_alt` | `0x4` | `0x190` | 99 | 102 |
| `mul_6_12_alt` | `0x4` | `0x270` | 155 | 158 |
| `sqr_8_16_alt` | `0x10` | `0x2a8` | 166 | 175 |
| `mul_8_16_alt` | `0xc` | `0x448` | 271 | 278 |

`build_arm` now reads both `read PC s = word (pc + k)` offsets from the query
(a generalised form of the existing x86 RIP parser), simulates exactly
`1--executed`, and remaps each decoded instruction index `i` to step
`i - entry/4`. This is the same range the upstream human proofs use
(`(1--49)`, `(1--71)`, `(1--99)`, `(1--155)`, `(1--166)`, `(1--271)`).

## 4. The close

`column_sum_post_text(&[operands])` is the upstream tail, parameterised by the
operands recovered from the parsed conclusion:

- square (`NatSquare`): `EXPAND_TAC "a"`;
- product (`NatProduct`): `MAP_EVERY EXPAND_TAC ["a"; "b"]`;

both followed by `REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES]`,
`ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE)`,
`DISCH_THEN(fun th -> REWRITE_TAC[th])` and `REAL_ARITH_TAC`. No limb count,
radix, operation spelling or task id is baked in; the operation selects the
operand list through the parsed conclusion, not through a name.

### Simulation backend

`4_8_alt` (entry 0) keeps the default Tekmerion backend
(`TEKMERION_ARM_ACCSTEPS_TAC`). The four non-zero-entry objects take the
upstream `ARM_ACCSTEPS_TAC`. This was forced by measurement, not preference: the
Tekmerion step tactic's liveness filter is indexed on decoded instruction
position, while the simulation step numbers are shifted by `entry/4`. For a
non-zero entry it drops still-live facts, leaving the upper output words as raw
memory reads; see the negative results in §6. An entry at the object start has
no shift and is unaffected.

## 5. Tests (all passing)

- `tests/structure_dispatch.rs::every_schoolbook_alt_object_is_classified_by_its_relations`
  — all six real `.o` files classify `Schoolbook`.
- `tests/structure_dispatch.rs::every_karatsuba_sibling_is_refused_on_its_relations`
  — the six non-`alt` siblings are refused with a named structural reason.
- `tests/structure_dispatch.rs::every_schoolbook_alt_size_emits_a_well_formed_column_sum_answer`
  — builds all six answers; asserts the queried `(1--executed)` span,
  `info.last == executed`, the square/product operand substitution, a balanced
  delimiter check, and a close ending in `REAL_ARITH_TAC`.
- `tests/structure_dispatch.rs::the_column_sum_mechanism_names_no_task_id`
  — scans the mechanism source (`schoolbook_accumulate` … the column-sum branch)
  for `arm.bignum_`, `.BIGNUM_`, `bignum_sqr_`, `bignum_mul_`, `_4_8`, `_6_12`,
  `_8_16` and finds none.

## 6. Negative results and diagnosis (reported, not hidden)

`sqr_6_12_alt` was tried three times before it closed. The failed answers and
eval directories were kept; no problem, setup or evaluator file was edited.

| attempt | answer | verdict | exact obstruction |
|---|---|---|---|
| `eval-20261201_235243` | `last = N-1`, unshifted indices | **FAIL** 1.810 s | `ARM_BASIC_STEP_TAC: Equality between two states is ill-formed` — the simulation ran past the queried stop into the `ldp [sp],#16` epilogue (step span too long by the entry/epilogue instructions) |
| `eval-20261201_235553` | corrected span, Tekmerion backend | **FAIL** 2.037 s | `REAL_ARITH …: linear_ineqs: no contradiction` — upper output words still `read (memory …) s99` |
| `eval-20261201_235830` | all-steps `[1..99]`, Tekmerion backend | **FAIL** 2.031 s | same `linear_ineqs` — proves the accumulator set was not the obstruction |
| `eval-20261201_235952` | upstream `ARM_ACCSTEPS_TAC`, all steps | **OK** 7.598 s | diagnostic only |
| `eval-20261202_000109` | same answer, `TEKMERION_LIVENESS=0` | **OK** 7.361 s | isolates the liveness filter |

The two successful diagnostics establish that the route and tail are sound and
that the obstruction is the Tekmerion liveness filter under a non-zero entry.
The shipped answer (`eval-20261202_000311`) is the emitter's unmodified output.

## 7. Official evaluator results (unmodified)

Each task was retrieved and emitted separately and run one at a time under
`tools/cap.sh` (external timeout >= evaluator timeout + compile; the evaluator's
tracked timeout was never changed). Verdict artefacts:

```
eval-20261201_235145  mul_4_8_alt   OK   PROFILE … 2.621 OK
  judge xxd: 4f4b ("OK"); errlog 0 lines
  cap.sh: group=1216206 rc=0 sampled_group_peak_rss_kb=840660 max_process_vmhwm_kb=824252

eval-20261202_000311  sqr_6_12_alt  OK   PROFILE … 7.429 OK
  cap.sh: group=1233331 rc=0 sampled_group_peak_rss_kb=822096 max_process_vmhwm_kb=805720

eval-20261202_000412  mul_6_12_alt  OK   PROFILE … 14.292 OK
  cap.sh: group=1235199 rc=0 sampled_group_peak_rss_kb=866664 max_process_vmhwm_kb=807892

eval-20261202_000519  sqr_8_16_alt  OK   PROFILE … 18.914 OK
  cap.sh: group=1237562 rc=0 sampled_group_peak_rss_kb=945656 max_process_vmhwm_kb=809424

eval-20261202_000630  mul_8_16_alt  OK   PROFILE … 48.948 OK
  cap.sh: group=1240596 rc=0 sampled_group_peak_rss_kb=877496 max_process_vmhwm_kb=816152
```

Verdict CSVs (verbatim body):

```
Problem,Verdict
arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT,OK
--,
SUMMARY,
OK,1

Problem,Verdict
arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT,OK
--,
SUMMARY,
OK,1

Problem,Verdict
arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT,OK
--,
SUMMARY,
OK,1

Problem,Verdict
arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT,OK
--,
SUMMARY,
OK,1

Problem,Verdict
arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT,OK
--,
SUMMARY,
OK,1
```

`free -g` before the family run: `total 125, used 36, free 76, available 88` (GB).

### Solver label

A raw `grep -c` of every emitted answer finds `CSAT` = 35 and
`BRIDGE_FINISH_KEEP_TAC` = 8. These occur in the **inlined library preamble**
that every answer carries (the same 35/8 for the already-published
`sqr_4_8_alt` answer and for every emitted answer here). The tactic installed on
`g` is

```
… ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_ARITH_TAC) g
```

with no `CSAT` or `BRIDGE_FINISH_KEEP_TAC` call on the close path. These closes
are not solver-assisted; they use the upstream `DECARRY_RULE` + `REAL_ARITH_TAC`
tail.

## 8. Files changed (SHA-256)

```
29422532584539cd643297accf6b90039dd5ae57e9d63b351fb862dae14e1fc3  src/tools/emit.rs
22069157bc783590cd35d21004f75e54c19f8b3a3e24100accf2be38d55722d6  tests/structure_dispatch.rs
```

`src/tools/shape.rs` is unchanged (`23ee53a7…`): `classify_mul` already
returned `Schoolbook` for all five. `src/tools/dropin.rs`, `src/tools/guard.rs`
and `tools/bridge_mul.ml` are unchanged. `research/axis-a/coverage.csv` and the
summary files were not touched.

Emitted answer SHA-256 (the bytes evaluated above):

```
c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649  mul_4_8_alt
8ba607f179a66317273dd7ba50a0f4ddc549daf21b400d505237bfc4d56b681f  sqr_6_12_alt
e7e27f7237ec93ec3476adcfbe847ea97dd91e9efcf73c4c2dfd1b9dd159be77  mul_6_12_alt
eec6fbacb04d411f631d3505ffdf59571e84a772fb22da5cc8e9dfd55b3afd38  sqr_8_16_alt
cf7dd1f136fe0b30e61f1086d9134888dfea557b9b0719ffb0d90f52fcc19503  mul_8_16_alt
```

The `4_8` square answer remains
`cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9`.

## 9. Required commands (verbatim result lines)

```
$ free -g                      # total 125 used 33 free 83 available 92
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.12s
    cap.sh: group=1243778 rc=0 sampled_group_peak_rss_kb=2053128 max_process_vmhwm_kb=839776
$ tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.13s
    cap.sh: group=1246224 rc=0 sampled_group_peak_rss_kb=1969200 max_process_vmhwm_kb=412592
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 209 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
$ tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
$ tools/cap.sh 12G -- cargo test --offline --test structure_dispatch
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.45s
$ tools/cap.sh 12G -- cargo test --offline --test tools_guard
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
$ tools/cap.sh 12G -- cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
$ bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
      --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
ROUTE_CONTRACT_OK               # exit 0
```

## 10. What remains for Karatsuba

The non-`alt` objects are still refused by structure; their named classes are
`widen-multiply`, `borrow-chain`, `sign-or-select-correction` or
`sign-extraction`, depending on which relation is met first. Nothing in this
receipt claims a Karatsuba close. The two measured gaps recorded in
`xcii3-sqr48-obstruction.md` still stand: a 32x32 `umull` lift (a `VAL_WORD`
analogue) and the signed Karatsuba middle term, which an unsigned additive
convolution cannot express. The `column_sum_post_text` mechanism is parameterised
by operands and limb counts only; it deliberately has no branch for a
borrow/sign middle term.
