# XCII.88 — `arm.bignum_sub.BIGNUM_SUB_CORRECT` closes (OK) through the shared arithmetic close (T9.1.1–T9.1.3)

Date: 2026-12-04. Branch `staging`, base `b9ce6dc`. Work on `staging` only.

## Result

`arm.bignum_sub.BIGNUM_SUB_CORRECT` is accepted by the **unmodified official
s2n-bignum-bench evaluator**: judge `OK`, `PROFILE arm.bignum_sub.BIGNUM_SUB_CORRECT 2.031 OK`.
The close is produced by the **same** function that closes `arm.bignum_add`, generalised
by a `subtracts: bool` selector (`arith_close_arm`). No second 700-line renderer is
landed. `emit.rs` has **212 insertions / 206 deletions (net +6)**; the subtraction-specific
fragments are ~110 lines (see §7). The addition close is re-verified unchanged in meaning:
judge `OK`, `PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.703 OK`.

## 1. `free -g` (required before long runs)

Start of the task:

```
               total        used        free      shared  buff/cache   available
Mem:             125          16          93           0          15         108
Swap:            125           0         125
```

After the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          17          91           0          16         108
Swap:            125           0         125
```

Project volume: `df -h /mnt/1tb_kingston` → `187G` free (86% used). No OOM; every build,
emit, combine and kernel run went through `tools/cap.sh` with cap `12G` for builds/tests and
`4G` for the evaluator (12G = min(12G, 108G/3)). One proof build at a time, never uncapped.

## 2. The evaluator protocol (actual)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii88/wd \
    --name arm.bignum_sub.BIGNUM_SUB_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer \
    --out ../../.bench/xcii88/wd/arm.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
ROUTE_REASON reason=arith-close form=sub arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote …/answer.txt mode=answer task=arm.bignum_sub.BIGNUM_SUB_CORRECT accumulate=[] bytes=376644
$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii88/wd 1
arm.bignum_sub.BIGNUM_SUB_CORRECT: syntactic check PASSED
eval-20261204_221147
$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261204_221147 1
cap.sh: group=63444 rc=0 sampled_group_peak_rss_kb=1016368 max_process_vmhwm_kb=889176
```

`eval-20261204_221147/arm.bignum_sub.BIGNUM_SUB_CORRECT.judge.txt`:

```
OK
```

`eval-20261204_221147/ml_files_arm_bignum_sub.run.outlog` (last line):

```
PROFILE arm.bignum_sub.BIGNUM_SUB_CORRECT 2.031 OK
```

### Determinism

Two independent emissions are byte-identical:

```
$ cmp -s /tmp/det1.txt /tmp/det2.txt && echo byte-identical
byte-identical
```

Answer size **376644 bytes**; SHA-256
`74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9`.
Re-emitting after the final clippy-only edit produced the same SHA.

### Addition non-regression (the shared path changed the addition text)

```
$ …/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out …/wdadd/…/answer.txt
ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote …/answer.txt mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ …/combine-answer-and-setup.py …/wdadd 1 ; …/run-answers.sh eval-20261204_221239 1
```

Judge `OK`; `PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.703 OK`; answer 376129 bytes
SHA-256 `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5`.
The emitted addition text differs from the XCII.85 bytes only in whitespace/parenthesisation
of the invariant (the relation is now built by one shared constructor); the kernel still
accepts it.

## 3. Allowed axioms / hypotheses / free variables

- **Axioms introduced: 0.** The judge writes `OK` only when
  `axioms_before = axioms_after` (`combine-answer-and-setup.py`, `bench_run`), i.e. the
  answer adds no axiom. The inlined single-limb transitions are not needed for subtraction:
  the body instantiates the setup's own `ACCUMULATE_SBB`, `ACCUMULATE_SBB_RZERO`,
  `ACCUMULATE_SBB_LZERO`.
- **Free variables in the goal: 9** — `p z m x a n y b pc` (from `query.txt`).
- **Top-level hypotheses (the `==>` antecedents): 3** — `nonoverlapping (word pc,0xd8)`
  with `(z,8*val p)`, and the two `x = z \/ …` / `y = z \/ …` non-overlap disjunctions.
- **`ensures` precondition conjuncts: 5** — `aligned_bytes_loaded`, `read PC`, `C_ARGUMENTS`,
  `bignum_from_memory (x,val m) = a`, `bignum_from_memory (y,val n) = b`.

Source: `.bench/xcii88/wd/arm.bignum_sub.BIGNUM_SUB_CORRECT/query.txt`; axiom accounting
from `combine-answer-and-setup.py`.

## 4. T9.1.2 — subtraction-free invariant

`proof_ir::TailStep::conservation` previously rendered the subtraction branch as
`bignum_from_memory(z,g) = w*carried + lowdigits a g - lowdigits b g`. That is only equal
under a non-negativity side condition and forces truncated natural subtraction in HOL Light.

It now renders the required form everywhere:

```
bignum_from_memory(z,g) s + lowdigits b (g) = lowdigits a (g) + w * carried
```

i.e. `Z_i + B_i = A_i + B^i * beta_i`. Every term is a non-negative sum. The close's own
invariants (`rel` in `arith_close_arm`) use the same shape. Test
`subtraction_free_conservation_has_no_truncated_natural_subtraction` asserts the rendered
term contains no ` - ` (and no `- lowdigits`) and that the subtrahend sits on the left.

## 5. T9.1.3 — carry value vs all-ones mask, derived from the decode

`proof_ir::CarryEncoding` now has four variants:

- `BooleanFlag` — a flag that is the mathematical carry/borrow (ARM `C` after `ADCS`,
  x86 `CF` after `ADD`/`ADC`/`SUB`/`SBB`);
- `InvertedBooleanFlag` — ARM `C` after `SBCS` is *no borrow*, so the borrow is `bitval(~C)`;
- `WordValue { width }` — a word holding the borrow as the 0/1 value (x86 `NEG` leaves the
  borrow itself in `RAX`), rendered `val(read r s)`;
- `WordMask { width }` — a word holding the borrow as an all-ones mask (x86 `SBB r,r` is
  `-CF`, i.e. `0` or `2^64-1`), rendered `bitval(val(read r s) = 2 EXP 64 - 1)`.

The **choice is derived by `derive::carry_encoding` from the decoded `InstructionSemantics`
of the step that writes the carried value**, not from a mnemonic table: `self_carry_materialisation`
selects the mask, a plain value-writing word selects the value, and the architectural flag
selects the boolean/inverted boolean by the decoded `Form`. Tests: one per encoding
(`carry_encoding_renders_one_term_per_variant`), a mask-vs-value inequality
(`a_borrow_mask_is_not_a_one_valued_word`), and the ARM/x86 derivation cases in
`derive::carry_encoding_tests`. The subtraction close obtains the carried flag register from
`derive::carried_flag_register` (dataflow: a step that both reads and writes the carry), so
`CF` is no longer hard-coded; a slice with no carry writer is refused.

## 6. T9.1.4 — no fallback register assignments

Operand registers still come from `argument_registers`; the index register from
`first_dest`; the phase offsets, counters and exits from `shape::LoopPlan` and
`derive::Step`; the carried flag from `derive::carried_flag_register`. There is no
hard-coded `X3`/`X5`/`CF`.

## 7. Shared vs specific split

One function, `arith_close_arm(subtracts: bool, …)`, renders both families.

**Shared (one copy):** operand/register/phase decoding; the clamp preamble; the
`n <= m` branch split; the two principal walks (both inducing at `MIN(m,n)`); the two
one-source tails; the pointer-difference preservation; the six `sim`/`body` recipes; the
three-exit disjunction; the phase/offset arithmetic; the final `ensure`/postcondition shell.

**Form-specific (selected by `subtracts`, which comes from the decoded `derive::Form`):**
the carried-relation text (`rel`); the postcondition equation and its integer-`rem`
reduction; the four per-limb arithmetic blocks (`ACCUMULATE_ADC*` vs `ACCUMULATE_SBB*`);
the two pad templates (`ENSURES_WHILE_UP_TAC` vs `ENSURES_WHILE_PUP_TAC` with the
`ZF`/`word_neg(word(bitval(~carryout)))` mask relation); three tail-seam rewrites.

**Architecture-specific:** ARM only. x86 is out of scope this cycle and is not routed here.

## 8. Files, added lines, commit

```
$ git --no-pager diff --stat
 src/tools/derive.rs   | 110 +++++++++++++++++++
 src/tools/emit.rs     | 418 +++++++++++++++++++++++++++++++-----------------------------------
 src/tools/proof_ir.rs |  82 +++++++++++++-
 3 files changed, 399 insertions(+), 211 deletions(-)

$ git --no-pager diff --numstat
110  0   src/tools/derive.rs
212  206 src/tools/emit.rs
77   5   src/tools/proof_ir.rs
```

- `src/tools/emit.rs`: **212 insertions / 206 deletions (net +6)**. Of the 212 insertions,
  ~110 are the subtraction-specific fragments (sub pad template, sub per-limb arithmetic,
  sub postcondition reduction, sub tail fragments); the rest are the shared
  relation/post/arith selection and the routing. 212 added lines is a **fraction (0.29)** of
  the **742** added for the addition close, and below the **250** ceiling for the family.
- `src/tools/proof_ir.rs` (+77/−5) and `src/tools/derive.rs` (+110): T9.1.2/T9.1.3 code
  and tests (independently required; not the renderer).

Changed: `src/tools/emit.rs` (the shared `arith_close_arm`, routing `Add | Sub`, `ROUTE_REASON
… shared=arith_close_arm`), `src/tools/proof_ir.rs` (subtraction-free conservation,
`WordMask`, tests), `src/tools/derive.rs` (`carried_flag_register`, `carry_encoding`, tests),
this receipt, `TODO.md`, `CHANGELOG.md` `[Unreleased]`.

Not changed: task statements, benchmark/setup/evaluator scripts, object files,
`research/axis-a/**` or any ledger aggregate, `README.md`, tags. `.bench/xcii88/**` is
git-ignored; no `.o` committed; nothing under `.bench/` committed.

## 9. Gates (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3200 12G -- cargo test --offline
… test result: ok … Doc-tests: 4 passed, 1 ignored
cap.sh: group=67420 rc=0 sampled_group_peak_rss_kb=2113956 max_process_vmhwm_kb=1347896

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1500 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile …
cap.sh: group=66746 rc=0 sampled_group_peak_rss_kb=1254156 max_process_vmhwm_kb=604528
```

## 10. Cap

Builds/tests/clippy at 12G, evaluator at 4G, one process group at a time, never uncapped.
Kernel-run peaks: sub `sampled_group_peak_rss_kb=1016368`; add `sampled_group_peak_rss_kb=942096`.
`free -g` before the long runs: 108 GB available (≥ 3× the 12G cap, as required). No cap fired.
