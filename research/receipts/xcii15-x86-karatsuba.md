# XCII.15 — the x86 non-`alt` fastmul siblings (`mulx` + `adcx`/`adox`)

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `22d8fbc` (working tree only; no branch,
  commit or push)
- **Result:** all six x86 non-`alt` fastmul targets are **closed** by the
  unmodified official evaluator with their **original statements**:

  | task | verdict | `PROFILE` prove (s) |
  |---|---|---:|
  | `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | `OK` | 3.135 |
  | `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | `OK` | 2.217 |
  | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | `OK` | 5.802 |
  | `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | `OK` | 9.892 |
  | `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | `OK` | 14.823 |
  | `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | `OK` | 33.965 |

- Each close is a **recogniser-gated structural close**, not a port: the
  tactic is generated from the decoded span plus the parsed conclusion (§1, §3).
  There is no staged-proof text, no block name, no per-task step boundary, and
  no fixed register. No new lemma was needed (`tools/bridge_signed.ml` is
  untouched).
- No regression: the twelve schoolbook answers are **byte-identical** to
  XCII.14, and the ARM 4_8/6_12 answers are byte-identical (§5).
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was
  edited; no object file is committed; `.bench/` is git-ignored.

## 1. The x86 structure (read from the assembly and the decoded fixtures)

The premise in the brief — that the x86 non-`alt` siblings are the Karatsuba
objects — is false for this upstream revision. They are **unsigned schoolbook
objects with `mulx` and two carry chains**, not the ARM signed-difference
Karatsuba recursion. Read from
`.bench/s2n-bignum/x86/fastmul/bignum_{mul,sqr}_{4_8,6_12,8_16}.S` and
`tests/fixtures/fastmul/decoded/x86/...`:

- **`mulx`** is the partial product: `mulx rH, rL, src` multiplies the implicit
  `rdx` multiplicand by `src` (64-bit GPR or `qword ptr` memory) and writes
  `rH:rL`. The multiplicand is loaded into `rdx` by a preceding `mov`.
- **`adcx d,s`** adds `s` into `d` with the CF chain; **`adox d,s`** does the
  same with the OF chain. The two chains are independent, which lets the code
  add one product half to the low column and the other to the high column in
  the same instructions.
- `xor r,r` zeroes the carry-materialisation register (`rbp`); `mov` loads the
  multiplicand and writes output limbs. There is **no** `sub`/`sbb`, no
  `cset`/`cmov`, no `cqo`, and no sign register anywhere in the six slices.
- Entry is after the prologue: `sqr_4_8` at trimmed offset 5, `mul_4_8` at 2,
  `sqr_6_12` at 10, `mul_6_12` at 6, `sqr_8_16` at 9, `mul_8_16` at 10. The
  queried postcondition stops immediately after the last store; the emitted
  `last` is the last-store step, and it matches the upstream proof's span
  exactly: `50, 64, 100, 132, 170, 224`.

The upstream proofs (`.bench/s2n-bignum/x86/proofs/bignum_{mul,sqr}_*.ml`) for
all six are the same shape:

```
X86_ACCSTEPS_TAC <EXEC> (1--N) (1--N) THEN
... DECARRY_RULE ... REAL_ARITH_TAC
```

i.e. one full-span simulation, then the carry relations handed to
`DECARRY_RULE`. That is the close the emitter now derives structurally.

## 2. The classifier (`src/tools/shape.rs`)

`classify_mul_x86` and its tests are **unchanged**: a `mulx` is still
`widen-multiply` and an `adcx`/`adox` is still `dual-carry` for the schoolbook
rule. A new, separate recogniser reads only decoded relations:

```
classify_mulx_dual_carry(steps: &[Step]) -> Result<MulxDualCarry, &'static str>
```

It requires:

- every `mulx` has exactly three operands; the first two are **distinct**
  64-bit GPR destinations (high, low), the source is a 64-bit GPR or a
  `qword ptr` operand (`mulx-operand-count`, `mulx-destination-not-64`,
  `mulx-destinations-not-distinct`, `widen-multiply` otherwise);
- **both halves of every `mulx` are read before that register is redefined**
  (`mulx-half-unused`); `mulx` destinations count as writes, only its source as
  a read, so a rewired or truncated product is refused;
- at least one `adcx` and one `adox`, each with two 64-bit GPR operands
  (`dual-carry-operand-form`, `dual-carry-missing-chain`);
- each chain has a decoded **source that is a `mulx` half**
  (`dual-carry-source-not-product`) — the chains are present as relations, not
  only as names;
- `xor r,r` zeroing and `mov` are admitted as in the schoolbook rule; any
  `mul`/`imul`, `sub`/`sbb`, shift, sign correction or real logical op is
  refused with the schoolbook rule's named reason.

`MulxDualCarry` returns the products (`hi`, `lo`, `src`, slice position) and
both carry-step lists.

**Flip test.** `src/tools/shape.rs` unit tests mutate one relation at a time in
a matching slice and observe the named refusal:

| mutation | verdict |
|---|---|
| `adox` → `adcx` (or `adcx` → `adox`) | `dual-carry-missing-chain` |
| `adcx` source → a non-product register | `mulx-half-unused` |
| `mulx` destinations made equal | `mulx-destinations-not-distinct` |
| source `qword ptr` → `dword ptr` | `widen-multiply` |
| insert `sbb` | `borrow-chain` |
| `mulx` → `mul` | `widen-multiply` |

`tests/structure_dispatch.rs` repeats it on the pinned `bignum_mul_4_8`
fixture: changing the first `adcx` source to `rbp` refuses with
`mulx-half-unused` / `dual-carry-source-not-product`. The six pinned objects are
accepted; the six `_alt` schoolbook objects and the schoolbook rule remain on
their own paths (the existing refusal test is unchanged and still passes).

## 3. The emitted close

`build_x86` tries the schoolbook rule first; only when it refuses does the new
recogniser run. On success the route is the same column-sum tail the twelve
schoolbook answers use, with the accumulate set equal to the **whole decoded
span `1--last`**:

```
preamble (ALL; digitize x[, y])
X86_ACCSTEPS_TAC <EXEC> [1;2;...;last] (1--last)
ENSURES_FINAL_STATE_TAC ... BIGNUM_EXPAND_CONV ...
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE)
DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_ARITH_TAC
```

Why the full span: a `mulx` product reaches `DECARRY_RULE` only through its
accumulated step, and the two carry chains interleave with plain `mov`s, so the
set is the span the upstream proof accumulates. The recogniser has already
pinned the structure, so this is not a blind accumulate-everything: a slice
without the relations is refused before emission. The operand list comes from
the parsed conclusion (`EXPAND_TAC "a"` for a square, `["a"; "b"]` for a
product); nothing names a task, limb count or register.

**Structural vs ported.** All six are **structural**. The tactic skeleton is
the same as upstream's human proof, but it is generated from the decoded span
and the recogniser/spec; no upstream proof text, lemma name or block constant
participates. This is **not** a port of a staged proof.

**Solver, by invocation.** The applied tail (everything after the final
`in`) contains no `CSAT`, `csat`, `SAT` or external-solver entry point. It calls
`X86_ACCSTEPS_TAC`, `DECARRY_RULE` and `REAL_ARITH_TAC` only. The `adcx`/`adox`
dual-carry relations are produced by the instruction semantics of the
simulation; `DECARRY_RULE` is HOL Light's interval rule and `REAL_ARITH_TAC` is
HOL Light's real-linear procedure. The answer still inlines `tools/csat_lib.ml`
and `tools/bridge.ml` because every answer does, but this route invokes none of
them.

## 4. Per-task table

| task | closes? | structural / ported | verdict | prove (s) | solver by invocation |
|---|---|---|---:|---:|---|
| `x86.bignum_mul_4_8` | yes | structural | `OK` | 3.135 | none (ACCSTEPS + DECARRY + REAL_ARITH; no CSAT/SAT) |
| `x86.bignum_sqr_4_8` | yes | structural | `OK` | 2.217 | none |
| `x86.bignum_sqr_6_12` | yes | structural | `OK` | 5.802 | none |
| `x86.bignum_mul_6_12` | yes | structural | `OK` | 9.892 | none |
| `x86.bignum_sqr_8_16` | yes | structural | `OK` | 14.823 | none |
| `x86.bignum_mul_8_16` | yes | structural | `OK` | 33.965 | none |

Official evaluator output, one task per run (unmodified
`combine-answer-and-setup.py` + `run-answers.sh` + `collect-verdicts.py`;
`tools/cap.sh --timeout … 12G`; `free -g` before the suite: available 91 GB):

```
x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT: syntactic check PASSED
PROFILE x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT 3.135 OK
Problem,Verdict
x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT,OK
SUMMARY,
OK,1

x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT: syntactic check PASSED
PROFILE x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT 2.217 OK
SUMMARY, OK,1

x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT: syntactic check PASSED
PROFILE x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT 5.802 OK
SUMMARY, OK,1

x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT: syntactic check PASSED
PROFILE x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT 9.892 OK
SUMMARY, OK,1

x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT: syntactic check PASSED
PROFILE x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT 14.823 OK
SUMMARY, OK,1

x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT: syntactic check PASSED
PROFILE x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT 33.965 OK
SUMMARY, OK,1
```

Cap accounting (`tools/cap.sh` stderr, verbatim):

```
cap.sh: group=1776473 rc=0 sampled_group_peak_rss_kb=941948  max_process_vmhwm_kb=880856   (mul_4_8 run)
cap.sh: group=1778742 rc=0 sampled_group_peak_rss_kb=993848  max_process_vmhwm_kb=882356   (sqr_4_8 run)
cap.sh: group=1780951 rc=0 sampled_group_peak_rss_kb=935744  max_process_vmhwm_kb=873740   (sqr_6_12 run)
cap.sh: group=1783263 rc=0 sampled_group_peak_rss_kb=1006296 max_process_vmhwm_kb=874856   (mul_6_12 run)
cap.sh: group=1785693 rc=0 sampled_group_peak_rss_kb=893152  max_process_vmhwm_kb=876864   (sqr_8_16 run)
cap.sh: group=1788316 rc=0 sampled_group_peak_rss_kb=1009108 max_process_vmhwm_kb=877380   (mul_8_16 run)
```

No cap fired; peak RSS is under 1 GB, far below the 12 G per-process limit.

Scope check: of the 31 `x86.bignum_{mul,sqr}*` tasks, only these six emit the
new `ROUTE_REASON reason=mulx-dual-carry route=column-sum`. The `_alt` six keep
the schoolbook route byte-for-byte; the held-out `p25519`/`p256k1` tasks are
refused before object lookup; the `p521` list-form parse gap is pre-existing
and unrelated.

## 5. Hash evidence (SHA-256)

Emitted with the final build (`emit --mode answer` / `emit_x86 --mode answer`).
"Applied tail" is the answer after the final `in\n`, excluding the inlined
library preamble.

New answers:

```
x86.bignum_mul_4_8   file 7b978f010be3c3846ae98326e8be30c6567af0f85222a3b343037b9c5c7bc790
                     tail 89cd792300602507faaea74edaa196a6b9e0c1e276f999220228ec3e43fd4ffd
x86.bignum_sqr_4_8   file d79d92d0a3d402f2846840bb0d5a268dfd7afe2a81542f890e18e0b7693d879f
                     tail 9236ef335b92fb32ffb27611152d041edcb39a71b8bc2c66c90e1b58703cc135
x86.bignum_sqr_6_12  file eda7aaddf0dc613a22f53db08d7eb15d34584b317282db45dc418bb0eae76961
                     tail 4fd0acc960c37fa4cce9df7cc959d95725f778c2509b7b1ef84a8dd60b303944
x86.bignum_mul_6_12  file aec2f42890846cc7abe978e7004692ccbfb45981a4847fe19579a0e6678321b5
                     tail 498bcac6bc1dff892c8864f24d5b40d254d00df4ac8655bef1ce6806d71b6390
x86.bignum_sqr_8_16  file c1d24d20199d8c1656b40c23780969912a3c67dd73abd41bcf0fbb18ff6f0134
                     tail a80287a92c098245aadea27e8ef523fa2adc4af5eb52ced674528e1358996667
x86.bignum_mul_8_16  file b9733f22753ac2185284426f37693a4d412842aecf7798292433d13c8a7c88ef
                     tail 57470391683bf0cbd56a5a84a9faab23ca09975c4261175c9d698fb198a1026a
```

The twelve schoolbook answers are **byte-identical** to XCII.14:

```
arm.bignum_mul_4_8_alt   c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
arm.bignum_sqr_4_8_alt   cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9
arm.bignum_mul_6_12_alt  9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac
arm.bignum_sqr_6_12_alt  b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352
arm.bignum_mul_8_16_alt  5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8
arm.bignum_sqr_8_16_alt  db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6
x86.bignum_mul_4_8_alt   eefab291cc26dba67a5e8e456307a75857640a3b75066b108aeb0ead7fbaeef9
x86.bignum_sqr_4_8_alt   ad4ac1e7329cfd14302f13404c547ba6511086f5fb4f05e8c4d035c11e37a0ba
x86.bignum_mul_6_12_alt  e703c1fb94388467b2e8cdf8feadff80b22ae2af9db12d9c5dd605b1559e3e56
x86.bignum_sqr_6_12_alt  d5d3596fe1bc9293529fbffd83d851a2a178a399687548cde291eaf578c01b2e
x86.bignum_mul_8_16_alt  faed78d133762ef6d0991a2fb2db3733e36f86283880adaaca8095e121a9a6c0
x86.bignum_sqr_8_16_alt  bb938b0f9f54c7b0056ac9c8f551803ee51d74763c75d7624bf589af9b1c75de
```

The ARM Karatsuba answers are also byte-identical to XCII.14:

```
arm.bignum_mul_4_8   609208e30e6f1853b0d4c44cc5871761087bedf4f6d000e60bc96e55d3394795
arm.bignum_sqr_4_8   d51d98cf13731f6e6d62d17d1417530352e48b79a5adef398612ff65fef37291
arm.bignum_mul_6_12  2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38
arm.bignum_sqr_6_12  8439a51a636f659ae881406ab35214bebc2ab0fa49c4983df2e0f745fd2077c6
```

No shared lemma changed, so no file/tail divergence arises in this task:
`tools/bridge_signed.ml` is untouched.

## 6. Validation (verbatim)

```
cargo test --offline                                  test result: ok. 225 passed; 0 failed
                                                      (lib; 225 = 222 + 3 new recogniser tests)
cargo test --offline --test structure_dispatch        test result: ok. 33 passed; 0 failed; 1 ignored
TEKMERION_REAL_OBJECTS=1 cargo test --offline --test structure_dispatch -- --include-ignored
                                                      test result: ok. 34 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings   Finished `dev` profile, rc=0 (no diagnostics)
```

Full `cargo test` and `clippy` ran through `tools/cap.sh --timeout 3600 12G --`;
`free -g` before the suite reported `available 91` GB. No object file, opam
switch or benchmark artefact is committed; the only modified files are
`src/tools/shape.rs`, `src/tools/emit.rs`, `tests/structure_dispatch.rs`, and
this receipt.

## 7. Remaining obstruction / scope

- None for the six targets. The structural route reached all six; no port was
  needed.
- The recogniser is deliberately narrow: it requires `mulx` products, both
  `adcx` and `adox` chains, and both halves of every product consumed. A slice
  that rewires, truncates or removes a relation is refused rather than
  reproved.
- The six `_alt` objects remain on the legacy-`mul` schoolbook route; the new
  code does not touch their path or their hashes.
- The `p521` x86 siblings still fail at query parsing
  (`cannot find nonoverlapping shape in query`), which predates this task and
  is unrelated to the `mulx` recogniser.
- No claim is made that the six are Karatsuba. They are not; the ARM
  signed-difference/ADK Karatsuba machine and its `BRIDGE_*` lemmas were not
  used.

## 8. Files

Written:
- `src/tools/shape.rs` — `MulxStep`, `MulxDualCarry`,
  `classify_mulx_dual_carry`, the half-consumption and carry-coupling
  predicates, and the unit tests.
- `src/tools/emit.rs` — the `mulx` route branch in `build_x86` (full-span
  accumulate set + the existing column-sum tail), the named route diagnostic,
  and the updated mechanism comment.
- `tests/structure_dispatch.rs` — the six-object positive gate, the
  real-fixture relation-flip test, and the emit-route test.
- this receipt.

`.bench/xcii15-top-*`, the `eval-*` directories and `/tmp` answers are scratch
under git-ignored/untracked paths. `tools/bridge_signed.ml`,
`src/tools/derive.rs`, `src/bin/emit_x86.rs`, `Cargo.*`, `TODO.md`,
`README.md`, the evaluator, `research/axis-a/**`, `src/episteme/**` and
`src/native/**` were not touched.
