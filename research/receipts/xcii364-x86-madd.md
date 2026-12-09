# XCII.364 — the x86 `madd` refusal reports a lowered invariant (T11.53.2, continued)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, no branch/commit/push (base `6cd7a99`).
- **Scope:** `src/tools/arith_derive/positional.rs` (two lowered diagnostic renderers),
  `src/tools/emit.rs` (x86 `madd` refusal rendering only), `tests/tools_derive.rs` (one
  regression test), this receipt. `TODO.md`, `research/axis-a/**`, the sealed targets and
  every golden answer are untouched.
- **Result in one line:** the blocker described in XCII.339 §7 was **already fixed for the
  emitted candidate** by XCII.340 (`81327 B / c41a40fd…`, zero `qword ptr [`, `@0`, `@1`);
  what still carried the raw decoded spellings was the *refusal diagnostic*. It now renders
  the invariant, inner summary, exit and inner-recursion blocks through the same
  `StateRoleMap`. The ARM answer is **byte-identical** (`123653 / f6397ed4…`). The x86 route
  still refuses fail-closed; the remaining blocker is unchanged and precise: the 12 GiB
  address-space cap fires in the first inner-body step to `s1`, and the `c4` overflow channel
  is unbound (XCII.340/XCII.341). Coverage stays **255/898**; no judge `OK`.

## 0. Resource record

`free -g` before the builds/captures (available stayed at 85–99 GB, i.e. ≥ 3 × 12 GiB):

```
              total        used        free      shared  buff/cache   available
Mem:             125          26          87           0          10          99
Swap:            125          15         110
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 127G 90%` (≥ 3 GB free throughout). Every allocating
command ran through `tools/cap.sh`; the full candidate and the prelude replay used the
default `12G`, the test/build commands used `8G`/`12G` as stated below. No HOL Light build
was run; `.bench/hol-light-stamp3` was not rebuilt. One proof-bearing process at a time;
the full candidate run is the XCII.340 artifact re-confirmed at this HEAD and is recorded
`capped` at the 12 GiB limit (AGENTS.md §7a), not retried with a larger cap.

## 1. Reproduction at this HEAD

### 1.1 The committed procedure

As in XCII.339 §2/§3 (artifacts `.bench/s2n-bignum/x86/generic/bignum_madd.o` and
`.bench/xcii339/x86madd/query.txt` were present; nothing was reconstructed):

```
$ tools/cap.sh --timeout 600 12G -- tools/capture_emitted.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt \
    --emit-bin target/debug/emit_x86 \
    --workdir .bench/xcii364/x86madd-answer-refuse
```

Before the change the refusal's invariant block was verbatim (excerpt):

```
invariant:
  2 EXP (64 * P) * (2 EXP 64*r14@P + r13@P) + ...
    + 2 EXP (3 * 64)*nsum {j | j < P} (\j. 2 EXP (64 * j) * nsum {k | k < N} (\k. c4 k))
  = nsum {j | j < P} (\j. 2 EXP (64 * j) * rsi[j + 1])
    + nsum {j | j < P} (\j. 2 EXP (64 * j) * nsum {k | k < N} (\k. (rax k * qword ptr [r12] k)))
```

Raw counts over the whole refusal: `qword ptr [` ×9, `@0` ×22, `@1` ×5. The top-level
refusal itself was (and is) the fail-closed x86 message:

```
=== emit refused (rc=1) ===
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd ...
  ... the answer assembly refuses: the x86 madd candidate now parses and typechecks
  (the decoded operands and versioned carries lower through the state role map, and the
  trimmed core exec rule is used), but it does not close: applying it to the x86 goal
  exhausts the 12G address-space cap during the first inner-body `X86_VACCSTEP_KEEP_TAC`
  step to `s1` (`Fatal error: allocation failure during minor GC`;
  max_process_vmhwm_kb=12317252). ...
EMITTED_SUBGOALS=unknown reason=the emitter refused before producing a tactic (rc=1)
```

So the XCII.339 §7 claim is **half superseded**: the derived relation *does* reach the
role map (XCII.340); the un-lowered spellings survived only in the diagnostic text that
the refusal prints. This receipt lowers that text too.

### 1.2 The emitted candidate is already lowered (measured, not assumed)

A scratch `emit_x86` with the fail-closed refusal bypassed (one token, `if false && …`,
**not committed**; source restored and rebuilt afterwards) produced:

```
$ target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii364/x86madd-probe/emitted.tactic
RC=0
81327 bytes  c41a40fd215e557fa6abf64d124ca2d24693f4327b096de74b20e2b02b606197
```

Grep over the candidate: `qword ptr [` = 0, `@0` = 0, `@1` = 0, `@` = 0. The bytes are
identical to XCII.340, so the renderer fix is present and unchanged at this HEAD.

### 1.3 The partial candidate (unchanged)

```
$ tools/cap.sh --timeout 900 12G -- tools/capture_emitted.sh ... --mode partial ...
emitted tactic: .../emitted.tactic bytes=676 sha256=b05446f31e195ced26ee3ffc48a0b12ef45b109d6ebaf4c53bc9d86efa73b5c6
CAPTURE_OUTCOME={"outcome":"Residual","problem":"2a988e9a…","attempt":"d9e7c436…","subgoals":2,"snapshot_sha256":"444d17ed…","snapshot_bytes":5029,"verified_close":false}
EMITTED_SUBGOALS=2
```

Byte-identical to XCII.339/XCII.340 (`676 / b05446f3…`, snapshot `444d17ed… / 5029 B`): the
partial skeleton does not inline the relation or the library.

## 2. The change (shared lowering, no task name)

The typed diagnostic renderer spells the derivation's own vocabulary. Those tokens are not
HOL terms on x86: `rax`/`qword ptr [r12]` are a register and a memory operand, and `r14@0`
is a versioned carried word. Two shared renderers now use the role map the emitted
candidate already uses:

- `render_positional_relation_lowered(rel, plan, roles)` — `invariant:` is
  `rel.outer_invariant(roles, plan.outer_index)`, `induction:` is
  `rel.inner_summary_lowered(plan, roles, None)`, `exit:` is
  `roles.lower_invariant_at(rel, &rel.outer.extent, Current)`; the `tactic:` block is the
  unchanged constructor sketch.
- `render_kernel_steps_lowered(rel, plan, roles)` — the inner recursion is
  `rel.inner_recursion_lowered(plan, roles)`; the terminal bridge is unchanged.

`emit.rs` captures the two unlowered strings where they are produced, then — **only for
`arch == "x86"`, after the role map is complete** — replaces those exact strings with the
lowered renderings. The ARM branch keeps the typed summary byte-for-byte, and no routine,
object path or task id is examined.

```
$ git --no-pager diff --stat
 src/tools/arith_derive/positional.rs |  48 +++++++++++++++++++++++++
 src/tools/emit.rs                    |  36 ++++++++++++++++---
 tests/tools_derive.rs                | 108 +++++++++++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 188 insertions(+), 4 deletions(-)
```

### 2.1 After the change

Same command as §1.1. The invariant/induction/exit/inner-recursion blocks now read:

```
invariant:
  read R10 s = word k /\ ... /\ bignum_from_memory(word x,m) s = a
  /\ 2 EXP (64 * k) * (2 EXP 64*val (read R14 s) + val (read R13 s))
     + bignum_from_memory(word z,p) s
     + 2 EXP (3 * 64)*nsum {r101 | r101 < k} (\r101. ...
         nsum {k | k < N} (\k. c4 k))
  = c + nsum {r101 | r101 < k} (\r101. ...
         (\k. (val (read (memory :> bytes64 (word_add (word y) (word (8 * (k))))) s)
             * val (read (memory :> bytes64 (word_add (word x) (word (8 * (k))))) s))))
  /\ c < 2 EXP (64 * p)
induction:
  inner summary: val (read R13 s) + 2 EXP 64*val (read R14 s) + ...
exit:
  2 EXP (64 * p) * (2 EXP 64*val (read R14 s) + val (read R13 s)) + ...
inner recursion:
  ENSURES_WHILE_PADOWN_TAC ... `\p1:num s. ((... val (read R13 s) ... h0 + l0 ...`
```

Measured raw-token counts:

| text | `qword ptr [` | `@0` | `@1` | invariant block clean |
| --- | ---: | ---: | ---: | --- |
| whole refusal, before | 9 | 22 | 5 | no |
| whole refusal, after | 4 | 14 | 3 | **yes** |
| emitted candidate (both) | 0 | 0 | 0 | **yes** |

The remaining 4/14/3 occurrences are **not** the invariant: they are the derivation-level
sentence `the inner body (counter RBX) composes per iteration to …` and the defect
operator's `corrected invariant`/`range obligation` at the register level (`rax@0`,
`r13@0`, `r14@N`). Those are per-iteration register facts with no array index, so the
index-aware limb lowering does not apply; they are labelled as the derivation's composition,
not as a HOL invariant. The four reported **invariant/induction/exit/inner-recursion** blocks
contain none of the raw spellings.

## 3. ARM byte-identity

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii364/arm.madd.answer
wrote ... bytes=123653
$ sha256sum .bench/xcii364/arm.madd.answer
f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
$ cmp .bench/xcii364/arm.madd.answer .bench/xcii340/goldens/arm.bignum_madd
ARM_IDENTICAL
```

It matches the XCII.339 golden `123653 / f6397ed4…`; the ARM route does not execute the
lowered-diagnostic replacement at all.

## 4. The x86 proof result at this HEAD

The probe artifact of §1.2 was applied in the genuine x86 prelude by the committed capture
driver (scratch binary `/tmp/emit_x86_xcii364_scratch`, sha256 `1d47fb38…`; **not
committed**):

```
$ tools/cap.sh --timeout 2400 12G -- tools/capture_emitted.sh ... --mode answer \
    --emit-bin /tmp/emit_x86_xcii364_scratch --workdir .bench/xcii364/x86madd-answer-full
emitted tactic: .../emitted.tactic bytes=81327 sha256=c41a40fd…
=== capture exit rc=134 ===
...
Generating HOL version of proof
Stepping to state s1
CPU time (user): 0.006896
Fatal error: allocation failure during minor GC
cap.sh: group=2785316 rc=134 sampled_group_peak_rss_kb=12317128 max_process_vmhwm_kb=12317128
CAPTURE_OUTCOME={"outcome":"ProcessFailed","problem":"2a988e9a…","attempt":"8ab7f216…","reason":"capture exited 134"}
```

**`capped`**, at the 12 GiB `RLIMIT_AS`: peak `12317128` KB (≈ 11.75 GiB) during the first
inner-body `X86_VACCSTEP_KEEP_TAC` step to `s1`, not a parse/type error. The candidate is
byte-identical to XCII.340 (`c41a40fd…`), so this confirms the XCII.340/341 diagnosis at
this HEAD. The independent non-cap blocker remains the unbound `c4` overflow channel
(XCII.341 §5): even past the cap, the preserved inner summary cannot supply `c4 (…)`.

### 4.1 The x86 prelude check

Asked for by T11.53.2; run capped, one process, sequentially (`free -g` above, 99 GB
available before the run):

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii339/x86-replay.sh \
    tools/madd_prelude_x86_check.ml .bench/xcii364/x86-prelude-replay '<the five>'
=== replay exit rc=0 ===
SUM_RECOVER hyps=0 mask=[1,2,3]
SUBS_LS_STATE hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_UPDATE_64 hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_POINTWISE_FRAME hyps=0 mask=[1,2,3]
===REPLAY_OK===
cap.sh: group=2778001 rc=0 sampled_group_peak_rss_kb=44592 max_process_vmhwm_kb=25392
```

`tools/madd_prelude_x86_check.ml` needed no change.

## 5. Regression test

`tests/tools_derive.rs`:

`the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged` —

1. runs `CARGO_BIN_EXE_emit_x86` on the real x86 `madd` object and requires the fail-closed
   refusal (no output file);
2. extracts the `invariant:`, `induction:`, `exit:` and `inner recursion:` blocks from the
   refusal and asserts none contains `qword ptr [`, `@0` or `@1`, and that each names the
   target state (`val (read`/`bignum_from_memory`);
3. asserts the product operands render as the source-array reads
   (`word_add (word x)`, `word_add (word y)`);
4. runs `CARGO_BIN_EXE_emit` on the ARM `madd` and pins the answer at `123653` bytes and
   `f6397ed4…`.

It skips cleanly when the `.bench` tree is absent.

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_derive
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Additional checks:

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib xcii340
test result: ok. 4 passed; 0 failed
$ tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --lib -- -D warnings
Finished `dev` profile … rc=0
```

### 5.1 Guard restored

`cargo test --offline --test tools_arith_derive` was red at HEAD (132 passed, 1 failed)
only because `the_emit_path_uses_the_shared_close` asserts
`!source.contains("fn madd_")` and the test-local helper added by `bc7c52b` (T11.58.3) was
named `madd_query`. It is now named `variable_madd_statement` (a name such as
`madd_test_query` would still have matched `fn madd_`). No production function was renamed
and the guard was not weakened.

```
$ grep -c "fn madd_" src/tools/emit.rs
0
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 133 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The guard's `render_positional_relation(` count remains exactly 1.

## 6. What is and is not claimed

- **Claimed:** at this HEAD the shared derivation already lowers the *emitted* x86 candidate
  (`81327 / c41a40fd…`, zero raw decoded spellings); the refusal now reports its invariant,
  inner summary, exit and inner recursion through the same role map (zero raw spellings in
  those blocks); the ARM answer is byte-identical (`123653 / f6397ed4…`); the five x86
  support lemmas prove `hyps=0 / mask=[1,2,3]`; the full candidate is `capped` at 12 GiB in
  the first inner step to `s1`.
- **Not claimed:** an x86 `madd` answer, a judge `OK`, a dependency-closed replay, or
  coverage 256. The x86 route still writes no answer file. The remaining blockers are the
  inner-simulation term blow-up (cap fires at `s1`) and the unbound `c4` overflow channel;
  lowering was not the remaining obstacle.
- Cross-ISA transfer, not discovery (protocol §14). The x86 `madd` statement and object are
  exposed; no sealed target or sealed ARM proof was read, probed or emitted.

## 7. Files

- `src/tools/arith_derive/positional.rs` — `render_positional_relation_lowered`,
  `render_kernel_steps_lowered`.
- `src/tools/emit.rs` — capture the two typed diagnostics, replace them with the lowered
  rendering for x86 after the role map is complete (ARM unchanged).
- `tests/tools_derive.rs` — the regression test above.
- `research/receipts/xcii364-x86-madd.md` — this receipt.

## 8. The authorised 32 GiB diagnostic run (T11.59 follow-up)

Decision recorded before the run: **one** diagnostic run at a 32 GiB cap was authorised
(available memory 110 GB, > 3 × 32 GiB). It is not a retry of the 12 GiB run and was not
repeated. `free -g` immediately before:

```
              total        used        free      shared  buff/cache   available
Mem:             125          14         100           0          11         110
Swap:            125          14         111
```

Command (the committed capture driver; the candidate is the pre-change `c41a40fd…`
artifact):

```
$ tools/cap.sh --timeout 2400 32G -- tools/capture_emitted.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt \
    --emit-bin /tmp/emit_x86_xcii364_32g --cap 32G --timeout 2400 \
    --workdir .bench/xcii364/x86madd-answer-32g
emitted tactic: ... bytes=81327 sha256=c41a40fd215e557fa6abf64d124ca2d24693f4327b096de74b20e2b02b606197
...
cap.sh: TIMEOUT after 2400s; process group 3667470 signalled (TERM then KILL)
cap.sh: group=3667470 rc=124 sampled_group_peak_rss_kb=142076 max_process_vmhwm_kb=136960
```

The captured console ends at:

```
1 basis elements and 0 critical pairs
Generating HOL version of proof
Stepping to state s1
CPU time (user): 0.006892
```

Facts and their limits:

- **It did not complete the first inner-body `X86_VACCSTEP_KEEP_TAC` step to `s1`** in
  2400 s. There is no `===RESIDUAL===`, no `Fatal error`, and no inner `cap.sh: group=` line.
- **It did not exhaust the 32 GiB cap in the 40 minutes.** The outer wrapper's sampled peak
  (`142076` KB) is not the proof's peak: the capture driver invokes its own
  `tools/cap.sh`, which `setsid`s the `capture.exe`, leaving the outer sampled group; that
  is the documented tree-sampling limitation. The inner peak is therefore **not measured**
  for this run — reported as such, not inferred.
- **Interpretation:** a fixed requirement of ~15 GiB is contradicted by the earlier
  cap-scaling pair (XCII.341: 3 GiB cap → 2.8 GiB peak; 12 GiB cap → 11.75 GiB peak) and by
  40 minutes without completion at 32 GiB. The step is **growing without a demonstrated
  bound** (or growing far beyond any reasonable bound); this one run cannot separate
  "unbounded" from "very large but finite". The term/hypothesis size at the step was **not
  obtained**; the run was killed at the step banner. No second 32 GiB run was made.

Per the decision, the result is recorded as `timeout/no-completion at 32G`, not retried.

## 9. The product index was the `a_k * b_k` defect — fixed

Before the fix, `inner_operand_indices` refused on the live x86 contract:

```
XDEBUG inner_indices=Err(NotADiagonal { left: 0, right: 0 })
  contract=OuterIndexRelation { outer_counter: "r10", inner_counter: "rbx", dest_index: "r10",
    store_base: "rsi",
    operand_left: LimbIndex { constant: -1, terms: {"r10": 1} },
    operand_right: LimbIndex { constant: 0, terms: {} },
    sum: LimbIndex { constant: -1, terms: {"r10": 1} },
    positional_exponent: "r10", positional_offset: -1, ... }
```

The decoder had folded the inner counter into a pointer base (`rdx = r10 - rbx`), leaving the
recorded per-operand forms degenerate (`0`,`0`) while the recorded **sum** was the correct
decoded diagonal `r10 - 1`. The lowering fell back to the bare binder for both operands, so
the invariant read `x[k] * y[k]` — a semantic defect, not a rendering choice.

Fix in `inner_operand_indices` (`src/tools/arith_derive/positional.rs`):

- certify the diagonal from the recorded decomposition
  (`operand_left + operand_right == sum`) and from the decoded diagonal
  (`sum == outer_counter + positional_offset`); refuse otherwise;
- derive the pair from the diagonal `D = outer + positional_offset`:
  `a = D + 1 - n`, `left = a + k`, `right = D - left`.

The x86 invariant now reads (`digit` form, §11):

```
nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)}
  (\k1. (bigdigit b (((r101 - 1) - ((r101 - n) + k1)))
        * bigdigit a (((r101 - n) + k1))))
```

i.e. `u + v = r101 - 1` with opposite indices, exactly the decoded x86 store limb
(`r10 - 1`). The ARM pair is unchanged because offset `0` reproduces
`a = outer + 1 - n`, `right = outer - left` byte-for-byte. Regression:
`xcii340_tests::the_x86_diagonal_uses_the_decoded_offset_and_not_matching_indices`, which
also refuses an inconsistent decomposition; the existing ARM index test still asserts the
old pair verbatim.

## 10. The `c4 = 0` conjunct on the inner summary

`inner_summary_lowered` now appends, for every summed unbound carry label it finds
(`nsum {k | k < N} (\k. c4 k)`), the prefix fact

```
(!t. t < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1) ==> c4 t = 0)
```

(the binder is freshened against the surrounding names). This is the overflow channel beyond
the three-word accumulator, and it is what the per-step simulation needs; without it `c4`
stayed a free `num -> num` (XCII.341 §5).

Bound and premises reused — **not rebuilt**:

- `ACC_BOUND_3WORD` (T11.27.2, already cited by `PositionalRelation::inner_body_obligation`):
  `C + z + N*(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3` for `C <= B^2-1`, `z <= B-1`,
  `N <= B-1` (no `m + n <= p` premise).
- The inner-body obligation cites that window at its `ENSURES_INIT_TAC`/`ARM_ACCSTEPS_TAC`
  step and discharges the 192-bit accumulator congruence with
  `ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL]`.

**Where it is discharged:** the 192-bit congruence is discharged there; the *new*
`c4 t = 0` conjunct is **not yet separately discharged** in the emitted tactic. It is now an
explicit, visible obligation of the inner P rule rather than a free function mismatch. This
is a real gap, recorded, not a claimed closure.

## 11. The general digit abstraction (term-size control)

Instead of a task-specific rewrite, `StateRoleMap` gained an opt-in `digit_operands` mode
(`with_digit_operands`). In that mode `element_read` renders a **source** array limb whose
value the frame already records as

```
bigdigit <value> (<index>)
```

instead of `val (read (memory :> bytes64 (word_add ...))) s`. The frame already carries the
correspondence `bignum_from_memory(word x,m) s = a` / `... = b`, and
`BIGDIGIT_BIGNUM_FROM_MEMORY` (present in the genuine x86 prelude,
`.bench/xcii34/gen/x25_prelude_x86.ml:45927`, not rebuilt) relates `bigdigit a u` to the
memory read for `u < m` and to `0` otherwise. This is the human proof's shape
(`bigdigit a i * bigdigit b j`) and keeps the compound `:>` read out of the stepped goal.
Destination limbs, the accumulator and the frame are unchanged; ARM does not enable the
mode, so the ARM answer is byte-identical.

Enabled for x86 `madd` (`roles = roles.with_digit_operands()` at the shared role-map site).
The resulting candidate is

```
81125 bytes  sha256=9a70ec09074a9b8724e477ce53c659d80345a69b4e1c466ca894244c27e81e16
```

The per-quotation parse/typecheck harness over all 508 quotations of that candidate:

```
===PARSE_DONE fails=0 total=508===
```

**Not claimed:** that this controls the blow-up in practice. The new candidate was **not**
proof-run: the one authorised 32 GiB run was spent on the pre-change artifact (§8), and the
32 GiB cap has not been raised or re-used. Making the stepper consume the `bigdigit` form
(the correspondence rewrite / the split load form) is the parked next step.

## 12. Validation at this HEAD

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 124 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 138 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --lib -- -D warnings
Finished `dev` profile … rc=0
```

ARM byte-identity re-checked after the changes:

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out …
123653 bytes  f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
$ cmp … .bench/xcii340/goldens/arm.bignum_madd
ARM_IDENTICAL
```

## 13. Park decision and precise blockers

Parked, not closed. The precise blockers, in order:

1. **The inner-body first step does not terminate**: at 32 GiB it was still at
   `Stepping to state s1` after 2400 s; the 3 GiB/12 GiB runs scaled with the cap. The
   requirement is not a fixed ~15 GiB; no bound is demonstrated. The `bigdigit` candidate
   (§11) is the intended control but has not been run.
2. **`c4 = 0` is stated, not discharged**: the prefix conjunct is in the inner summary; the
   per-step `c4 t = 0` step under `ACC_BOUND_3WORD` is not in the emitted tactic.
3. **The digit-to-memory correspondence is not yet consumed by the stepper**: the candidate
   parses/typechecks, but the `X86_VACCSTEP` rewrite that replaces `bigdigit a u` with the
   loaded word (or the split load form) is the remaining wiring.

**Not claimed:** an x86 `madd` answer, closure, a judge `OK`, a dependency-closed replay, or
coverage 256. Coverage stays 255/898. No sealed target was read, probed or emitted; the x86
`madd` is the exposed analogue. No further 32 GiB run was made, and no rendering-only cycle
is proposed as a close.

## 14. Files in this follow-up

- `src/tools/arith_derive/positional.rs` — decoded-offset diagonal
  (`inner_operand_indices`), `summed_carry_labels` + `c4 = 0` prefix conjunct,
  `StateRoleMap::digit_operands` / `with_digit_operands` + `bigdigit` element rendering,
  the new regression test.
- `src/tools/emit.rs` — enable `digit_operands` for x86 `madd`.
- `tests/tools_derive.rs` — the regression test now pins `bigdigit a/b` and the `c4` conjunct.
- `research/receipts/xcii364-x86-madd.md` — this receipt (32 GiB decision and follow-up).

## 15. T11.61.6 — isolated inner transition and the digit↔memory correspondence

Scope and constraints (unchanged): branch `staging`, **no commit/push**, no sealed target
read/probed/emitted, **one** process at a time, every allocating command through
`tools/cap.sh` at the default `12G`, and **no** full/unbounded replay of the 81 KB
candidate. This section does not re-run the candidate.

### 15.1 Resource record

`free -g` immediately before the capped run (available 96 GB ≥ 3 × 12 GiB):

```
              total        used        free      shared  buff/cache   available
Mem:             125          29          47           0          47          96
Swap:            125          30          95
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 118G 91%` (≥ 3 GB free). No HOL Light build was run;
the genuine prelude `.bench/xcii34/gen/x25_prelude_x86.ml` and its prebuilt `.cmx` were
reused. The replay ran under `tools/cap.sh --timeout 1500 12G`.

### 15.2 The chosen transition and its two operand reads

The transition is the **first inner-body step** — the same `s1` step whose `12G`/`32G`
runs are `capped`/`timeout` in §4/§8:

```
X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`]
```

It is the decoded first loop instruction (`objdump -d -M intel
.bench/s2n-bignum/x86/generic/bignum_madd.o`):

```
47: lea r12,[rcx+rax*8]              (* x base + max(i-n,0)*8 *)
4b: lea r11,[r9+rdx*8-0x8]           (* y base + max(i-p,0)*8 - 8 *)
50: mov rax,QWORD PTR [r11+rbx*8]    (* s1: y source limb *)
54: mul QWORD PTR [r12]              (* s2: x source limb; memory unchanged *)
```

`R9 = y`, `RCX = x` in the frame. The emitted candidate's own product step names the same
pair, with `k = MIN (i+1) m - (i'+1)`:

- x read: `read (memory :> bytes64 (word_add (word x) (word (8 * k)))) s` (taken at
  `s0`; memory is equal to `s1`);
- y read: `read (memory :> bytes64 (word_add (word y) (word (8 * (i - k))))) s1`, whose
  wrapped decoded address (`... + 18446744073709551608`, i.e. `- 8`) the candidate proves
  equal to the natural form at the product step.

The frame carries `bignum_from_memory(word x,m) s = a`,
`bignum_from_memory(word y,n) s = b`, and the destination
`bignum_from_memory(word z,p) s = z0`.

### 15.3 The standalone correspondence script

`.bench/xcii364/bigdigit-correspondence/correspondence.ml` (git-ignored; **not** added to
the tracked tree) is proved by the existing capped replay harness
`.bench/xcii339/x86-replay.sh` against the genuine x86 prelude. It repacks the prelude's
`BIGDIGIT_BIGNUM_FROM_MEMORY` (`.bench/xcii34/gen/x25_prelude_x86.ml:45927`) from its
conditional form

```
bigdigit (bignum_from_memory(base,k) s) u
  = if u < k then val(read (memory :> bytes64(word_add base (word(8*u))))) s else 0
```

into the frame-consuming `bigdigit -> memory read` direction the stepper needs. Three
lemmas, all proved in the prelude (statements abbreviated to the load-bearing part):

- `X86_BIGDIGIT_MEMORY` — general base:
  `bignum_from_memory(base,k) s = a ==> !u. u < k ==>
   bigdigit a u = val(read (memory :> bytes64(word_add base (word(8*u)))) s)`.
- `X86_MADD_INNER_SOURCE_READS` — the transition's pair `x[k]`, `y[i-k]`:
  `bignum_from_memory(word x,m) s = a /\ bignum_from_memory(word y,n) s = b /\
   k < m /\ i - k < n ==>
   bigdigit a k = read(x[k]) /\ bigdigit b (i - k) = read(y[i-k])`.
- `X86_MADD_INNER_DEST_READ` — the exit's `z[i]`:
  `bignum_from_memory(word z,p) s = z0 /\ i < p ==>
   bigdigit z0 i = read(z[i])`.

Command (capped, one process, sequentially):

```
$ tools/cap.sh --timeout 1500 12G -- .bench/xcii339/x86-replay.sh \
    .bench/xcii364/bigdigit-correspondence/correspondence.ml \
    .bench/xcii364/bigdigit-correspondence/work \
    '("X86_BIGDIGIT_MEMORY",X86_BIGDIGIT_MEMORY); ("X86_MADD_INNER_SOURCE_READS",X86_MADD_INNER_SOURCE_READS); ("X86_MADD_INNER_DEST_READ",X86_MADD_INNER_DEST_READ)'
```

Actual output (verbatim):

```
=== replay exit rc=0 ===
X86_BIGDIGIT_MEMORY hyps=0 mask=[1,2,3]
X86_MADD_INNER_SOURCE_READS hyps=0 mask=[1,2,3]
X86_MADD_INNER_DEST_READ hyps=0 mask=[1,2,3]
===REPLAY_OK===
cap.sh: group=762075 rc=0 sampled_group_peak_rss_kb=300204 max_process_vmhwm_kb=300300
real  0m55.041s
user  0m56.193s
sys   0m2.334s
```

The `hyps=0 / mask=[1,2,3]` stamp is the same one the canonical `madd` lemmas carry: the
three correspondence facts are proved, not assumed. Peak RSS of the proof-bearing
process is `max_process_vmhwm_kb=300300` (~293 MiB), far under the `12G` cap; the
55.0 s wall is the whole capped round trip (compile, link, evaluate), not a proof search
that scales with `m`. The outer wrapper's small sampled group (`45 MB` in the earlier
runs) is the documented `setsid` sampling limitation of AGENTS.md §7a; the inner `cap.sh` line
above is the real peak.

### 15.4 Representation cost (node metric)

The script's `x86_tsize` counts one node per `Var`/`Const` plus one per `Comb`/`Abs`.
Measured, with the same indices:

| term | nodes | chars |
| --- | ---: | ---: |
| bridge `X86_BIGDIGIT_MEMORY` statement | 80 | — |
| source pair statement | 180 | — |
| destination statement | 84 | — |
| inline read `val(read (memory :> bytes64(...)))` | 35 | — |
| digit read `bigdigit a k` | 5 | — |
| inline product (two reads, `*`) | 77 | 143 |
| digit product (`bigdigit a k * bigdigit b (i-k)`) | 17 | 33 |

So one source operand costs 35 nodes inline versus 5 as a digit (7×), and the product
pair 77 versus 17 (4.5×; 143 versus 33 characters). This is the term that sits in the
*stepped* goal; the candidate file is only `81125` vs `81327` bytes because the fixed
proof template dominates the byte count, not because the operand representation is
unchanged. The correspondence lemma statement (80 nodes) is proved once; the cost that
recurs in the stepped goal is the operand term, 5 versus 35 nodes.

### 15.5 Is the bridge consumed by the stepper?

Measured mechanically over the candidate `.bench/xcii364/x86madd-probe/digit.tactic`
(`81125 / 9a70ec09…`):

- `BIGDIGIT_BIGNUM_FROM_MEMORY` appears **8 times**, and every occurrence lies after the
  `region=inner-exit ... component=carriers` marker (char offsets ~64744–71380). Those
  uses convert a `s7`/`s1` memory read *into* a `bigdigit` for the exit reindex — the
  **opposite** direction, and not in the body.
- The `region=inner-body ... transition=body` block (char offsets ~42170–54887) contains
  **0** `bigdigit`, **0** `BIGNUM_FROM_MEMORY`, and 11 raw `read (memory :> bytes64 …)`
  terms.

Therefore the body's `s0 -> s1` step still works with the raw memory reads, and the
invariant's `bigdigit a/b` summands are **not** connected to them by the emitted tactic.
The forward direction (`bigdigit -> memory read`) is exactly what §15.3 now supplies.
The stepper does not yet consume it; that is the missing wiring, not a missing lemma.

### 15.6 What is and is not claimed

- **Claimed, measured:** the first inner-body transition is the `s1` `mov`; its two
  source operands are `x[k]` and `y[i-k]`, `k = MIN(i+1) m - (i'+1)`; the prelude's
  `BIGDIGIT_BIGNUM_FROM_MEMORY` repacks to the frame-consuming form in the
  `bigdigit -> memory read` direction; all three lemmas are `hyps=0 / mask=[1,2,3]` at a
  ~293 MiB peak and 55 s round trip; the digit representation is 5 vs 35 nodes per read
  and 17 vs 77 per product; the candidate's body block does not consume the bridge.
- **Not obtained:** the term size and hypothesis count of the *stepping goal itself*.
  Getting those requires executing the machine-code spec (the same heavy path, or a new
  goal-extraction harness), which this task did not authorise; the standalone script was
  the permitted alternative. The sizes above are the correspondence terms, not the step
  goal.
- **Not claimed:** an x86 `madd` answer, closure, a judge `OK`, a dependency-closed
  replay, or coverage 256. Coverage stays **255/898**. The candidate was not proof-run.

### 15.7 Next required step

1. Wire `X86_MADD_INNER_SOURCE_READS` (and, for the exit, `X86_MADD_INNER_DEST_READ`)
   into the `s0 -> s1`/`s2` body step so the invariant's `bigdigit` summands rewrite to
   the loads before `final_arith`; discharge `k < m` and `i - k < n` from the sum window
   (`k = MIN(i+1)m - (i'+1)`, `i - k = n - 1 - k1`). Then re-run the **one** capped step.
2. Discharge the per-step `c4 = 0` prefix conjunct under `ACC_BOUND_3WORD` (stated in
   §10, still not in the emitted tactic).

Neither step is done here; no full replay was launched.

### 15.8 Files in this follow-up

- `.bench/xcii364/bigdigit-correspondence/correspondence.ml` — the three correspondence
  lemmas and the `x86_tsize` measurements (git-ignored, not committed).
- `.bench/xcii364/bigdigit-correspondence/work/` — replay harness output.
- `research/receipts/xcii364-x86-madd.md` — this section.

## 16. T11.61.6 follow-up — the single-step wiring attempt: the wall is the `p=0` base case, not `s1`

Scope: branch `staging`, **no commit/push**, no sealed target, **one** process at a time,
every allocating command through `tools/cap.sh` at `12G`, and **no** full/unbounded replay
of the 81 KB candidate. All runs below are instrumented scratch captures under the
git-ignored `.bench/xcii364/s1probe/`; none is the emitted candidate.

### 16.1 Resource record

`free -g` before the runs (available stayed 79–95 GB, ≥ 3 × 12 GiB):

```
              total        used        free      shared  buff/cache   available
Mem:             125          46          35           1          36          79
Swap:            125          29          95
```

Disk `/dev/nvme1n1p1 1.3T 1.2T 118G 91%`. No HOL Light build; the genuine prelude and
its `.cmx` were reused. The `c4` replay is the same capped harness as §15.

### 16.2 What was attempted

Two instrumented captures were built from the digit answer
(`.bench/xcii364/x86madd-probe/digit.tactic`, `81125 / 9a70ec09…`):

1. `s1probe/capture.ml` — the real prologue, then a probe immediately before
   `X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1"`; the probe prints the goal and
   `exit 0`, so the `s1` step itself is never run.
2. `s1probe/staged/`, `s1probe/nezero/`, `s1probe/pzero/`, `s1probe/pzero_metis/` —
   markers that print/exit at successive boundaries (`inner-initial` end, body-branch
   start, `p≠0` branch start, `p=0` after-simulation, `p=0` pre-`METIS`).

An inline-candidate mirror (`s1probe/inline_pre/`, from the `81327 / c41a40fd…` answer)
was run for comparison. Everything was wrapped in `tools/cap.sh --timeout 1200 12G`.

### 16.3 Result: the cap is the `p=0` `ASM_METIS_TAC`

| probe | wall | peak `vmhwm` | rc | output |
| --- | ---: | ---: | ---: | --- |
| digit, exit before `s1` | 16m22.6s | 12,317,500 KB | 134 | (no probe line; capped) |
| digit, exit after `s1` | 16m19.7s | 12,317,124 KB | 134 | (no probe line; capped) |
| inline, exit before `s1` | 16m11.7s | 12,317,340 KB | 134 | (no probe line; capped) |
| staged (init-end / body-start) | 16m34.2s | 12,317,184 KB | 134 | neither marker |
| `p≠0` start marker | 16m18.1s | 12,317,408 KB | 134 | marker not reached |
| `p=0` exit after `X86_SIM_TAC … [1]` | 59.0s | 307,356 KB | 0 | **`REACHED_PZERO_AFTER_SIM TSIZE=207 HYPS=27`** |
| `p=0` exit before `ASM_METIS_TAC` | 59.0s | 307,032 KB | 0 | **`REACHED_PZERO_PRE_METIS TSIZE=45 HYPS=27`** |

The `p=0` start goal is `TSIZE=447 HYPS=14`; after its one-step/early-exit simulation it
is `207 / 27`; after the `BIGNUM_FROM_MEMORY_BYTES` rewrites and the `m = 0`, `n = 0`
substitutions it is `45 / 27`, reached in 59 s. The **only** tactic after that point in
that branch is

```
ASM_METIS_TAC[MULT_CLAUSES; ADD_CLAUSES]
```

so the 12 GiB is consumed there. The success of the pre-`METIS` exit at 307 MB and the
16-minute 12 GiB cap of every run that continues past it are the same experiment with and
without that one tactic.

Consequences:

- **The isolated body `s1` step is never reached.** `ASM_CASES_TAC \`p = 0\`` is the first
  `THENL` split, and its branch runs (and caps) before the `p ≠ 0` branch, the
  `inner-initial` and the body.
- **This corrects §4/§8 of this receipt.** The `Stepping to state s1` banner there is
  printed by the `p=0` branch's `X86_SIM_TAC … [1]`, not by the body
  `X86_VACCSTEP_KEEP_TAC … "s1"`. The earlier attribution of the cap to the body step is
  not supported by these markers; the measured boundary is the `p=0` `ASM_METIS_TAC`.
- The digit operand abstraction, `X86_MADD_INNER_SOURCE_READS`, `X86_MADD_INNER_DEST_READ`
  and the `c4 = 0` channel are all downstream of the `p=0` branch and cannot be consumed
  while it caps. The digit and inline candidates cap at the same place and the same peak
  (`12,317,5xx` vs `12,317,3xx` KB), so the representation change is not the lever here.

### 16.4 The `c4 = 0` arithmetic, proved standalone

The per-step `c4` channel is the 192-bit accumulator's fourth word. Its arithmetic content
is proved, independent of the step, in
`.bench/xcii364/bigdigit-correspondence/correspondence.ml` (`ACC_BOUND_3WORD` is the
candidate's own lemma, re-proved here against the prelude, and
`X86_MADD_C4_STEP_ZERO` derives the `DIV 2^192 = 0` form):

```
X86_BIGDIGIT_MEMORY          hyps=0 mask=[1,2,3]
X86_MADD_INNER_SOURCE_READS  hyps=0 mask=[1,2,3]
X86_MADD_INNER_DEST_READ     hyps=0 mask=[1,2,3]
X86_MADD_C4_STEP_ZERO        hyps=0 mask=[1,2,3]
===REPLAY_OK===
cap.sh: group=786128 rc=0 sampled_group_peak_rss_kb=299236 max_process_vmhwm_kb=299396
real 0m55.180s
```

`X86_MADD_C4_STEP_ZERO` statement size `TSIZE_C4_ZERO=232`. So the `c4 = 0` arithmetic is
ready; it is not inserted into the emitted tactic because the step it belongs to is not
reached.

### 16.5 Exact next blocker and next step

**Blocker:** `ASM_METIS_TAC[MULT_CLAUSES; ADD_CLAUSES]` in the `p = 0` base case of the
emitted tactic exhausts the 12 GiB cap on a 45-node goal with 27 hypotheses. Meson is being
handed every assumption of the base case (the `bytes_loaded` term, the `ALL
nonoverlapping` facts, the frame equations and the arithmetic bounds); it search-explodes
rather than closing a goal that is essentially an arithmetic identity over the final
reads.

**Next step (not done here):** replace that `METIS` call with a directed close — e.g.
`DISCARD_ASSUM` the `bytes_loaded`/code facts, then `ASM_REWRITE_TAC[MULT_CLAUSES;
ADD_CLAUSES]` plus `ARITH_TAC`, or a `SUBGOAL_THEN` that isolates the needed
`read`-value equations — and re-run the **one** capped p=0 case. Only after that closes
can the `p ≠ 0` branch, the `inner-initial`, the body `s1` step and the §15 correspondence
wiring be reached and measured. No full replay was launched.

### 16.6 Files in this follow-up

- `.bench/xcii364/s1probe/` — instrumented captures (digit/inline pre-`s1`, staged,
  `p≠0` marker, `p=0` after-sim and pre-`METIS`) and their logs (git-ignored).
- `.bench/xcii364/bigdigit-correspondence/correspondence.ml` — adds `ACC_BOUND_3WORD`
  (re-proved) and `X86_MADD_C4_STEP_ZERO`, `TSIZE_C4_ZERO`.
- `research/receipts/xcii364-x86-madd.md` — this section.

Not claimed: an x86 `madd` answer, closure, a judge `OK`, a dependency-closed replay, or
coverage 256 (still 255/898).

## 17. T11.61.6 follow-up — the `p = 0` cap was under-simulation, not meson (XCII.364)

Scope: branch `staging`, **no commit/push**, no sealed target, **one** process at a
time, every allocating command through `tools/cap.sh` at `12G`, and **no**
full/unbounded replay of the candidate. All runs are instrumented scratch captures
under the git-ignored `.bench/xcii364/s1probe/`; none is the emitted x86 artifact.

### 17.1 Resource record

`free -g` before the first run (available `78` GB, >= 3 x 12 GiB), before the
`p != 0` run, and after the last run:

```
# before the first run
              total        used        free      shared  buff/cache   available
Mem:             125          47          34           1          37          78
Swap:            125          29          95
# before the p != 0 run
Mem:             125          48          33           1          37          77
Swap:            125          29          96
# after the last run
Mem:             125          47          46           1          25          78
Swap:            125          31          93
```

Disk `/dev/nvme1n1p1 1.3T 1.2T 117G 91%`. No HOL Light build; the stamp3 prelude
and its `.cmx` were reused. Every proof run is the same capped harness as §15/§16
(`build_run_dir.sh`, `--timeout 1200 12G`).

### 17.2 The corrected diagnosis: the residual is a false RIP equality

§16.5 named the blocker `ASM_METIS_TAC[MULT_CLAUSES; ADD_CLAUSES]` on "a 45-node
goal with 27 hypotheses" and inferred the goal was "an arithmetic identity over the
final reads". Dumping the goal (rather than only its size) refutes that: after the
emitted one-step simulation the residual is

```
word (pc + 13) = word (pc + 132)          TSIZE=45  HYPS=27
```

i.e. `word (pc + 0xd) = word (pc + 0x84)` (decoded from the raw constructor tree:
`word` applied to `+ pc 13` and `+ pc 132`). The statement entry is `pc + 0xa`
(`mov %rdx,%rbp`, trimmed address `0xa`); after **one** instruction RIP is
`pc + 0xd`. The ensures demands `pc + 0x84`. The equality is **false**, so meson does
not fail fast — it searches a proof that does not exist until the 12 GiB cap.

The p=0 early return is `mov %rdx,%rbp; xor %rax,%rax; test %rdi,%rdi; je 0x88`
(four instructions; `je` target trimmed `0x84 = pc + 0x84`). The emitted `[1]`
under-simulates it. This corrects §16.5: the close was never the blocker, and no
directed close (`DISCARD_ASSUM` + `ARITH_TAC`, or `SUBGOAL_THEN` on the reads) can
discharge a false goal.

### 17.3 Root cause and fix

Two changes in `src/tools/emit.rs`:

1. **The early-return length is derived, not fixed.** `pub fn zero_trip_steps(
   arch, query, steps)` counts the decoded steps from the statement entry (the first
   `read RIP/PC s = word(pc + ...)`; offset `0` on ARM, where the statement enters at
   `word pc`) to the first conditional branch, inclusive. ARM enters *at* the branch
   (`cbz p, Lend`), so the length is `1`; x86 enters before the `mov`/`xor`/`test`
   prologue, so the length is `4`. `zero_trip` emits `[1]` when the length is `1`
   (ARM byte-identical) and `(1--n)` otherwise.
2. **The `p = 0` close is directed on x86.** With the correct length the branch leaves
   exactly **one** goal, `0 = a * b + c`, with the operand equations `0 = a`, `0 = b`,
   `0 = c` (`TSIZE=15 HYPS=36`). `ARITH_TAC` cannot close it (non-linear) and
   `ASM_REWRITE_TAC` rewrites the hypothesis `0 = a` the wrong way (`0 -> a`). The
   directed close substitutes the `0 = t` hypotheses with `SUBST_ALL_TAC (SYM th)` and
   finishes with `ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]`. It is emitted for x86
   only; ARM keeps the previous `ASM_METIS_TAC` byte-for-byte.

The recipe is unchanged; only the simulation length and (on x86) the final close
change. Every step is a kernel tactic, so the proof stays sound: no axiom, no new
hypothesis.

### 17.4 The one capped `p = 0` case now closes

Re-run of the single branch (`.bench/xcii364/s1probe/`):

| capture | simulation | residual | close | peak `vmhwm` | closes |
| --- | --- | --- | ---: | ---: | :--: |
| `pzero_dump` (as §16) | `[1]` | `word (pc + 13) = word (pc + 132)`, 45 / 27 | — (capped in §16 at 16m22.6s) | 12,317,500 KB | no |
| `pzero_close` | `(1--4)` | `0 = a * b + c`, 15 / 36 | `ASM_METIS_TAC`: **4.710 s** | 356,528 KB | **yes** |
| `pzero_directed` | `(1--4)` | `0 = a * b + c`, 15 / 36 | directed: **0.002 s** | 304,180 KB | **yes** |

`METIS_ELAPSED=4.710 LEFT=0` and `METIS_ELAPSED=0.002 LEFT=0` are the timings of the
two closers on the single residual goal. Running the full tail in-context
(`pnezero_directed`) also reaches the `p != 0` branch, so the branch closes rather
than only the isolated residual.

### 17.5 The `p != 0` branch: reached, then fails (no cap)

With `p = 0` closed, the `ASM_CASES` sibling runs:

```
REACHED_PNEZERO_START TSIZE=447 HYPS=14
```

`REPEAT CONJ_TAC` yields exactly four obligations (four `AFTER_CONJ` markers). Then:

- **Body** (`TSIZE=1418`): the inner-step simulation runs `s1 .. s13` and fails with
  `Failure("X86_CONV: can't find `read RIP .. = ..` from ths")` — the XCII.340
  inner-body symptom, caught by the branch `TRY` guard.
- **Exit** (`TSIZE=887`): `X86_SIM_TAC (1--9)` runs, then
  `Failure("seqapply: Length mismatch")` — a `THENL` branch-count mismatch inside the
  discovered-invariant exit — propagates out of `e` and aborts the attempt.

Peak `313,464 KB` (`max_process_vmhwm_kb=308,728`): **no cap**. The exact next
blocker is the `p != 0` **exit** obligation's `seqapply: Length mismatch`, preceded
by the body's inner-step `X86_CONV` failure at `s13`. Neither is a memory problem.

### 17.6 Tests and goldens

- New `tests/xcii364_x86_madd_zero_trip.rs`: five tests, all pass, including the
  committed objects (`x86 -> 4`, `arm -> 1`) and the no-branch fallback.
- Existing `tests/xcii210_body.rs`, `tests/xcii245_zero_trip.rs`,
  `tests/xcii253_x86_madd_decode.rs`: all pass.
- **ARM is byte-identical.** `emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o --mode answer` regenerated
  `123,653` bytes, `diff -q` identical to `.bench/xcii364/arm.madd.answer`. The
  zero-trip fragment is the same 495 bytes, and the x86-only directed close does not
  occur in the ARM answer.
- The **x86 emitted artifact is unchanged**: `assemble_madd_candidate` still returns
  the fail-closed refusal before `zero_trip`, so `(1--4)` and the directed close are
  latent until that refusal is lifted. This run did not lift it and did not emit an
  x86 candidate.

### 17.7 What is and is not claimed

Claimed/measured: the `p = 0` base case closes under a `12G` cap (`4.710 s / 356 MB`
with the existing meson, `0.002 s / 304 MB` with the directed close); the §16.5
attribution ("meson exhausts the cap on an arithmetic identity") is corrected to
"a fixed `[1]` under-simulates a four-step early return, so the residual is false";
the exact next blocker is the `p != 0` exit `seqapply: Length mismatch`.

Not claimed: an x86 `madd` answer, closure, a judge `OK`, a dependency-closed replay,
a full-candidate run, or **coverage 256** (still 255/898).

### 17.8 Files in this follow-up

- `src/tools/emit.rs` — `zero_trip_steps`, and `zero_trip` uses it (ARM `[1]`, x86
  `(1--4)`; directed close on x86).
- `tests/xcii364_x86_madd_zero_trip.rs` — the focused test.
- `.bench/xcii364/s1probe/{pzero_dump,pzero_close,pzero_directed,pnezero,pnezero_directed}`
  and `.bench/xcii364/arm_madd_now2.answer` — captures and the regenerated ARM answer
  (git-ignored).
- `research/receipts/xcii364-x86-madd.md` — this section.

## 18. T11.62.3.1 — reverse the operand orientation, measure the step goal, and locate `s13`

Scope: branch `staging`, **no commit/push**, no sealed target, **one** process at a time,
every allocating command through `tools/cap.sh` (12 GiB for the proof runs, 8 GiB for
`cargo`), and **no** full/unbounded replay of the candidate. The stepper run is an
instrumented scratch capture under the git-ignored `.bench/xcii364/s1probe/bodyprobe/`;
it is not the emitted x86 artifact.

### 18.1 Resource record

`free -g` before the instrumented capture (available `75` GB), before the timed re-run
(`73`), before the library run (`72`), before the ARM re-emit (`70`) and before the
`cargo` tests (`70`); every reading is ≥ 3 × 12 GiB. Disk
`/dev/nvme1n1p1 1.3T 1.2T 117G 91%`. The prelude and its `.cmx` were reused; no HOL Light
build was run.

### 18.2 The `s13` blocker is in the inner-**initial**, not the body

`§17.5` said "the inner-step simulation runs `s1 .. s13` and fails at `s13`" and attributed
it to the body (`TSIZE=1418`). Instrumenting every step of the `(3.1)` inner-initial
`X86_ACCSIM_TAC BIGNUM_MADD_EXEC [] (1--14)` and of the `(3.2)` body separates the two:

| capture step | before step (TSIZE/HYPS/RIP asms) | outcome |
| --- | --- | --- |
| `init_s1` | 1495 / 36 / 1 | ok |
| … | 1219 / 43 / 1 | ok |
| `init_s12` | 1219 / 36 / 1 (`read RIP s11 = word (pc + 65)`) | ok |
| `init_s13` | **1219 / 35 / 0** | **`Failure("X86_CONV: can't find read RIP .. = .. from ths")`** |
| `body_s1` | 1373 / 44 / 1 | ok |
| `body_s2 … body_s7` | 1267 / — / 2…7 | all ok (one goal) |

`pc + 65` is decimal (`0x41` trimmed): at `init_s12` the current instruction is the
conditional branch `jbe` (original offset `0x45`, `jbe 0x6b`). Its post-state carries **no**
unconditional `read RIP` assumption (RIP asm count drops to `0`), so `init_s13` (`lea
r12,[rcx+rax*8]`, original `0x47`) cannot decode. The blocker is therefore a
**conditional-RIP** step: the branch condition `rbx - rax <= 0` is not resolved from the
section's assumptions, so the simulated state keeps a conditional RIP rather than
`read RIP s13 = word(pc + 0x43)`. This is an arithmetic/flag fact about the branch, not a
term-size fact about the digit operands.

The `(3.2)` body has only `s1 .. s7` and **all seven steps succeed**, each leaving exactly one
goal. So the earlier "body runs `s1..s13`" attribution is corrected: `s1..s13` is the
inner-initial prologue/loop-entry simulation `(1--14)`.

### 18.3 The reversed orientation and the measured step goal

`T11.62.3.1`: instead of rewriting `bigdigit` **into** the 35-node inline load, the two
source loads are stated **before** stepping in the reverse direction,

```
read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i+1) m - (i'+1)))))) s0
  = word (bigdigit a (MIN (i+1) m - (i'+1)))
read (memory :> bytes64 (word_add (word y) (word (8 * (i - (MIN (i+1) m - (i'+1))))))) s0
  = word (bigdigit b (i - (MIN (i+1) m - (i'+1))))
```

each proved from the obligation's own frame (`read (memory :> bytes (word x,8*m)) s0 = a`,
`… word y … = b`) through `READ_EQ_WORD_BIGDIGIT` and the index bounds
`X_SRC_INDEX_BOUND` / `Y_SRC_INDEX_BOUND`. The instrumented body measured:

| point | TSIZE | HYPS | notes |
| --- | ---: | ---: | --- |
| body start, before abstraction | 1373 | 44 | |
| after inserting the two oriented facts | **1373** | **46** | conclusion unchanged; +2 facts |
| after one capped step `body_s1` | 1267 | 65 | one goal |
| after `body_s7` (end of body) | 1267 | 269 | one goal |

The stepping goal's conclusion does not shrink when the facts are added (the `while`
invariant dominates it); the abstraction adds two hypotheses and, at the arithmetic close,
lets `val (read …) = bigdigit …` replace the 35-node read with the 5-node atom (measured
`TSIZE_INLINE_READ=35`, `TSIZE_DIGIT_READ=5`, product `77` vs `17`).

**The abstraction does not resolve `s13`.** The failing step is upstream in the inner-initial
and fails because its RIP is conditional; no operand fact can fix that. Per the brief this
run stopped at the next blocker and did not run the exit or the full candidate.

Wall time of the single capped execution: **56.3 s**; peak RSS
**`max_process_vmhwm_kb=308680`** (~301 MiB), far under 12 GiB. The build-time run peaked at
`307960` KB. The capture runs the p=0 branch (which closes) and the four `p ≠ 0` obligations;
it does not run the full candidate.

### 18.4 The per-step `c4 = 0` conjunct from the range engine

The `range_engine` (`T11.62.1`) certificate for `x86_madd_bounds(64).c4_zero` is
`RadixFold { corollary: "RADIX_FOLD_BOUNDED", derived: 0 }` and its exact goal is

```
(A = B^3*c4 + low_three_words /\ 0 <= low_three_words /\
 A <= 6277101735386680763155224689365789489249393205895336296445) ==> c4 <= 0
```

with `B = 2 EXP 64` and the right-hand side equal to `B^3 - 2*B^2 + 4*B - 3`. The engine
derives that numeral from the digit bounds (`C <= B^2-1`, `z <= B-1`, `N <= B-1`); the
derivation is a witness, not a kernel discharge (XCII.362 §7). The kernel discharge is now
`X86_MADD_C4_ZERO_FROM_RANGE` in `tools/bigdigit_correspondence.ml`,

```
!A c4 low. A = (2 EXP 64) EXP 3 * c4 + low /\ 0 <= low /\
           A <= 6277101735386680763155224689365789489249393205895336296445
           ==> c4 = 0
```

proved through the generic `CARRY_ZERO_FROM_BELOW_WINDOW` (`A = B^3*c4 + low /\ A < B^3
==> c4 = 0`) — no `ACC_BOUND_3WORD`-shape prefix. Both are `hyps=0, mask=[1,2,3]`.

### 18.5 The tracked, reproducible library and runner

The scratch script under `.bench/xcii364/bigdigit-correspondence/` is now tracked as
`tools/bigdigit_correspondence.ml`, with the small runner
`tools/run_bigdigit_correspondence.sh` (defaults to `.bench/bigdigit-correspondence-run`,
`.bench/hol-light-stamp3`, `.bench/xcii34/gen`; every compile/link/run capped, one
process). Ten lemmas prove `hyps=0, mask=[1,2,3]`:

```
X86_BIGDIGIT_MEMORY              READ_EQ_WORD_BIGDIGIT
X86_MADD_INNER_SOURCE_READS      X86_MADD_INNER_DEST_READ
X_SRC_INDEX_BOUND                Y_SRC_INDEX_BOUND
X_SRC_READ                       Y_SRC_READ
CARRY_ZERO_FROM_BELOW_WINDOW     X86_MADD_C4_ZERO_FROM_RANGE
===BIGDIGIT_CORRESPONDENCE_OK===
TSIZE_INLINE_READ=35  TSIZE_DIGIT_READ=5
TSIZE_INLINE_PRODUCT=77  TSIZE_DIGIT_PRODUCT=17
===REPLAY_OK===
cap.sh: group=1305790 rc=0 sampled_group_peak_rss_kb=44540 max_process_vmhwm_kb=25692
real 0m55.713s
```

### 18.6 Tests and ARM byte-identity

- `tests/range_engine.rs` gains `the_x86_madd_top_carry_reports_its_exact_goal`, which
  asserts the `c4 <= 0` goal text and prints it. `cargo test --test range_engine`: **11
  passed**.
- `xcii364_x86_madd_zero_trip` **5 passed**, `xcii253_x86_madd_decode` **2 passed**,
  `xcii245_zero_trip` **5 passed**; `cargo clippy --all-targets -- -D warnings` clean.
- **ARM is byte-identical.** `emit` was rebuilt from the current `src/tools/emit.rs` and
  regenerated `.bench/s2n-bignum/arm/generic/bignum_madd.o` in `--mode answer`:
  `bytes=123653`, SHA-256 `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05`,
  identical to `.bench/xcii364/arm.madd.answer` (`diff -q`).

### 18.7 What is and is not claimed

Claimed/measured: the exact `s13` blocker is a conditional `jbe` RIP with no `read RIP`
assumption at `init_s13` (TSIZE 1219 / HYPS 35 / RIP 0), which corrects §17.5; the body
`(3.2)` steps `s1..s7` all succeed; the reversed, pre-step `read = word (bigdigit …)` facts
are consumable (TSIZE 1373/44 → 1373/46, then one step → 1267/65) but do not resolve `s13`;
the `c4 = 0` conjunct is closed from the range engine's exact goal with a generic window
lemma; the correspondence is now tracked and reruns at 55.7 s / ~25 MiB; the ARM answer is
byte-identical.

Not claimed: an x86 `madd` answer, closure, a judge `OK`, a dependency-closed replay, a
full-candidate run, or **coverage 256** (still 255/898). The `s13` conditional-RIP step and
the exit's `seqapply: Length mismatch` remain open. No commit and no push.

### 18.8 Files in this follow-up

- `tools/bigdigit_correspondence.ml` — the tracked proof script (ten lemmas).
- `tools/run_bigdigit_correspondence.sh` — the capped runner.
- `tests/range_engine.rs` — `the_x86_madd_top_carry_reports_its_exact_goal`.
- `.bench/xcii364/s1probe/bodyprobe/` — the instrumented capture, `build.log`,
  `run_timed.log` (git-ignored).
- `research/receipts/xcii364-x86-madd.md` — this section.

## 19. T11.62.3.2 — the inner-initial `jbe` predicate: it is a `RBP`-pinning defect

Scope: branch `staging`, **no commit/push**, no sealed target, **one** process at a
time, every allocating command through `tools/cap.sh` (`12G` for the proofs, `8G`
for `cargo`), and **no** full/unbounded replay of the candidate. The stepper runs
are instrumented scratch captures under the git-ignored
`.bench/xcii364/s1probe/{bodyprobe,keepinitprobe}/`; none is the emitted artifact.

### 19.1 Resource record

`free -g`: available `65` GB before the instrumented runs, `61` before the
`RBP`-enabled run, `58` before the library run and before the ARM re-emit; all
≥ 3 × 12 GiB. Disk `/dev/nvme1n1p1 1.3T 1.2T 117G 91%`. Prelude reused; no HOL
Light build.

### 19.2 What the `jbe` actually contains

The inner-initial `(3.1)` is `X86_ACCSIM_TAC BIGNUM_MADD_EXEC [] (1--14)`. Its
`X86_SINGLE_STEP_TAC` **discards the old state** every step, so the flags set by
the `sub rbx,rax` at `s11` are gone by `s12`; the `jbe` is decoded but not
resolved, and `s12`'s state carries no unconditional `read RIP`. Changing only
the stepper to **keep** the step equation and `RBX/RAX/RDX/R10/CF/ZF/SF/OF`
makes the `jbe` state visible:

```
read RIP s12 =
  if val (if val (word_add (word i) (word 1)) < val (read RBP s6)
          then word_add (word i) (word 1) else read RBP s5)
       < val (if val (word_add (word i) (word 1)) < n
              then word 0 else word_sub (word_add (word i) (word 1)) (word n))
     \/ val (word_sub (that minuend) (that subtrahend)) = 0
  then word (pc + 103) else word (pc + 67)
```

So `s13` now reaches the decoder (RIP facts present) but the RIP stays
**conditional**, and the step fails with `tryfind` instead of
`can't find read RIP`. The condition is exactly
`val X < val Y \/ val(word_sub X Y) = 0`.

### 19.3 The two enabling facts, and what is missing

1. **`RBP` is not pinned.** The decoded minuend is `read RBP s6`, but the
   emitted outer invariant carries `read RDX s = word m` and **no**
   `read RBP s = word m`; the `mov rbp,rdx` prologue step is before the `(3.1)`
   pre-state. Adding `read RBP s = word m` to the outer invariant makes the
   condition above reduce to `word m` in place of `read RBP s5` (measured:
   `init_s13` HYPS `564 → 579`, the condition now in pure min/max form).
2. **The predicate.** With `RBP = word m`, the compare is the pure-num
   predicate `0 < MIN(i+1)m - ((i+1)-n) ==> min > max`, and its two flag
   falsities. These are now proven standalone in the tracked library:

```
INNER_TRIP_POSITIVE hyps=0 mask=[1,2,3]
INNER_TRIP_FLAGS hyps=0 mask=[1,2,3]
```

### 19.4 Result: `s13` does not decode (yet), and why

| stepper | `init_s13` TSIZE | HYPS | RIP asms | failure |
| --- | ---: | ---: | ---: | --- |
| discarding (emitted) | 1219 | 35 | 0 | `can't find read RIP` |
| keeping, no `RBP` | 1219 | 564 | 13 | `tryfind` |
| keeping + `RBP = word m` | 1219 | 579 | 13 | `tryfind` |

The remaining gap is **not** the predicate's truth (it is proven) but its
delivery: (a) `RBP = word m` must be added to the invariant, and (b) the
conditional resolver `X86_FORCE_CONDITIONAL_CONV` rewrites with the hypotheses
and `WORD_NUM_RED_CONV` but does **not** run arithmetic, while the `val(word_add …)`
normalisation that would feed it the pure-num predicate is precisely where the
flag rewrite stalls. So the emitted `(3.1)` still leaves the branch conditional;
this run did not reach the exit.

Measured wall/peak of the single capped `(3.1)` run: **61.9 s**,
`max_process_vmhwm_kb=309148` (~302 MiB); the no-`RBP` variant peaked at
`305752` KB. Keeping the step equations is a real cost: HYPS rose from 35 to 564.

### 19.5 Tests and ARM byte-identity

- `tools/bigdigit_correspondence.ml` gains `INNER_TRIP_POSITIVE` and
  `INNER_TRIP_FLAGS`; the runner now reports **12** lemmas, all
  `hyps=0 mask=[1,2,3]`, in 55.2 s / max `25552` KB.
- `emit` was rebuilt from the current `src/tools/emit.rs`; ARM
  `--mode answer` on `.bench/s2n-bignum/arm/generic/bignum_madd.o` reproduces
  `bytes=123653`, SHA-256
  `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05`,
  `diff -q` identical to `.bench/xcii364/arm.madd.answer`.

### 19.6 What is and is not claimed

Claimed/measured: the `s13` blocker is a conditional `jbe` whose minuend
`read RBP` is unpinned; a keeping stepper makes the condition visible but it
stays conditional; the branch predicate is proven standalone; adding
`RBP = word m` reduces the condition to the pure min/max form; the exact sizes,
wall time and peak; ARM byte-identical.

Not claimed: an x86 `madd` answer, closure, a judge `OK`, a dependency-closed
replay, a full-candidate run, or **coverage 256** (still 255/898). `s13` does not
decode yet, and the exit's `seqapply: Length mismatch` is untouched. No commit,
no push.

### 19.7 Exact next step

1. Add `read RBP s = word m` to the emitted outer invariant (a pinned-prologue
   conjunct) so the `(3.1)` pre-state and the keeping stepper see it.
2. Deliver the proven predicate to the branch: either supply
   `~(read CF s11 \/ read ZF s11)` before `s12` (with the `val(word_add …)`
   normalisation), or extend the conditional resolver with the arithmetic step.
3. Only then re-run the single capped `(3.1)`; if it closes, the next blocker is
   the exit's `seqapply: Length mismatch`.

### 19.8 Files in this follow-up

- `tools/bigdigit_correspondence.ml` — adds `INNER_TRIP_POSITIVE`,
  `INNER_TRIP_FLAGS`.
- `tools/run_bigdigit_correspondence.sh` — reports the two new lemmas.
- `.bench/xcii364/s1probe/keepinitprobe/` — the keeping-stepper capture,
  `build2.log` (no `RBP`) and `build_rbp.log` (with `RBP = word m`) (git-ignored).
- `research/receipts/xcii364-x86-madd.md` — this section.

## 20. T11.63.5 — the generic branch-resolution obligation; the x86 inner-initial `jbe` resolves

Scope: branch `staging`, **no commit/push**, no sealed target, **one** process at a
time, every allocating command through `tools/cap.sh` (`12G` for the HOL capture,
`8G` for `cargo`), and **no** full/unbounded replay of the candidate. The capture is
the instrumented scratch `.bench/xcii364/s1probe/branchres/` (git-ignored); it is not
the emitted artifact.

### 20.1 Resource record

`free -g` before the timed capture: available `99` GB (≥ 3 × 12 GiB). Before the
isolated pure-probe: available `60` GB. Disk `/dev/nvme1n1p1 1.3T 1.2T 115G 91%`.
Prelude reused; no HOL Light build.

Timed capped `(3.1)`-bearing capture:

```
cap.sh: group=1774048 rc=0 sampled_group_peak_rss_kb=359036 max_process_vmhwm_kb=359036
real    1m10.450s
user    1m10.678s
sys     0m1.293s
```

Peak `359036` KB (~350 MiB), well under the 12 GiB cap. The run executes the whole
scratch tactic, but only the inner-initial passes work; the remaining `TRY` arms fail
fast. This is the same convention as §19.

### 20.2 The change (general, no routine name)

1. **`src/tools/arith_derive/flags.rs`** gains [`ConditionCode`], the authoritative
   decode of what a conditional x86 branch *reads* (`jbe`/`jna` = `CF \/ ZF`, `jb` =
   `CF`, `ja` = `~CF /\ ~ZF`, …), its `reads()`, `negate()` and HOL `render(state)`.
   This is the read-side counterpart of `x86_flag_model` (the write side).
2. **`src/tools/arith_derive/branch.rs`** (new) is the branch-resolution obligation:
   `decode_branch(compare, branch)` verifies, through `x86_flag_model`, that every
   flag the branch reads is **written and defined** by the compare; otherwise it
   returns a typed `BranchRefusal` (`NotACompare`, `NotConditional`,
   `UnknownFlagModel`, `FlagsNotProduced`, `UndefinedComparison`).  With a
   `BranchCertificate` (edge + numeric fact + loop-bound premise) it **resolves** to
   that edge and exposes the flag fact to assume; without one it **splits** into the
   two typed paths (predicate and complement).  Nothing in the module names a
   routine, a register or a step number.
3. **`src/tools/emit.rs`** gains `decoded_padown_idiom_x86` /
   `decoded_padown_x86_branch` (the decoded `... cmovb ...; sub; jbe` clamp idiom),
   `x86_padown_branch_resolution` (renders the obligation through `resolve_branch`),
   and `X86_PADOWN_BRANCH_HELPERS` (the inline `INNER_JBE_WORD` kernel discharge).
   The x86 inner-initial arm of `inner_padown_close_checked` now uses that resolution
   before stepping the `jbe`.  The ARM arm is untouched (the branch is gated on
   `x86`), so the ARM answer is byte-identical.

The first two are the general feature; the third applies it to the decoded x86
clamp. No `madd`-specific tactic was added.

### 20.3 The pure obligations, proved standalone

An isolated capped prelude probe (`.bench/xcii364/branchoblig/`) proves the arithmetic
face of the x86 `sub rbx,rax; jbe`, with `RBP = word m` and the decoded `cmovb` clamp:

```
INNER_TRIP_POSITIVE hyps=0 tsize=110
INNER_TRIP_FLAGS hyps=0 tsize=186
INNER_JBE_WORD hyps=0 tsize=390
INNER_JBE_TAKEN_WORD hyps=0 tsize=284
===BRANCH_OBLIG_PROBE_OK===
```

`INNER_JBE_WORD` is exactly the not-taken face
`~(val lower < val upper) /\ ~(val(word_sub lower upper) = 0)`; the arithmetic
normalisation that unlocks it is `val(word n)=n`, `val(word m)=m`,
`val(word_add (word i)(word 1)) = i+1`, cases on `i+1<m` / `i+1<n`, then
`VAL_WORD_SUB_CASES`, `VAL_WORD_0/1`, `DIMINDEX_64`, `ASM_ARITH_TAC`.  The earlier
`try_fact "branch_pred"` (§19) failed because it ran `ARITH_TAC` before this
normalisation and without the loop-bound hypothesis.

### 20.4 The capped `(3.1)` now passes the `jbe`

The keeping stepper makes the flag relations visible at `s11`; the obligation asserts
`~(read CF s11 \/ read ZF s11)` from those relations and `INNER_JBE_WORD`, and the
`jbe` step then has an unconditional RIP:

```
BRANCH_RESOLVE_BEFORE HYPS=522
BRANCH_RESOLVE_ASSERTED HYPS=524
BSTEP_OK init_s12 TSIZE=1219 HYPS=582 GOALS=1
AFTERS12_HYP 1 : read RIP s12 = word (pc + 67)
BSTEP_OK init_s13 TSIZE=1219 HYPS=649 GOALS=1
BSTEP_OK init_s14 TSIZE=1219 HYPS=725 GOALS=1
```

`pc + 67` is `pc + 0x43`, the fall-through target.  The brief's label says `s13`; the
unconditional fact is carried by **`s12`** (the state `init_s12` produces, i.e. the
`jbe`'s successor), and `init_s13` then decodes the `lea` at `pc+0x43`, producing
`s13` at `pc+0x47`.  Both `init_s13` and `init_s14` succeed; the old
`X86_CONV: can't find \`read RIP .. = ..\`` and `tryfind` failures are gone.  Goal
size stays `1219`; hypotheses rise `522 → 524` at the assertion and `582 → 649 → 725`
across the two decoded steps.  Wall/peak as §20.1.

### 20.5 The next blocker: the exit's `seqapply: Length mismatch`

With `(3.1)` through, the capture still ends in
`ANSWER_EXCEPTION: Failure("seqapply: Length mismatch")`.  Instrumenting the four
guarded discovered-invariant obligations (`EXIT_OPEN_0..3`) shows exactly one fires:

```
EXIT_OPEN_3
ANSWER_EXCEPTION: Failure("seqapply: Length mismatch")
```

`EXIT_OPEN_3` is the **conservation** obligation
`2 EXP (64 * val (read R10 s9)) * (2 EXP 64*val (read R14 s9) + val (read R13 s9)) +
bignum_from_memory(word z,p) s9 + 2 EXP (3*64)*nsum … = c + nsum …`.
Its emitted proof is the guarded `(TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
ASM_REWRITE_TAC[]) THEN ALL_TAC)`, which does **not** close it.  The enclosing
`SUBGOAL_THEN conservation ASSUME_TAC THENL [proof; ALL_TAC]` therefore yields two
goals (the open conservation and the original), and the following `stitch` is applied
to both.  Its first `CONJ_TAC THENL [ … ; … ]` then sees **three** goals with two
tactics — the `seqapply: Length mismatch`.  The cause is the open guarded obligation,
not a mis-typed exit; closing the conservation (or making the stitch's `THENL`
goal-count-independent) removes the mismatch.

### 20.6 Tests and ARM byte-identity

- New `tests/xcii364_branch_resolution.rs`: **9 passed**, pinning taken, not-taken,
  unresolved (typed split), refused (flag not produced / undefined / non-conditional),
  the x86 clamp recognition (and that the ARM gate rejects it), and the rendered
  `~(read CF s11 \/ read ZF s11)` obligation.
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- Targeted re-run: `xcii364_branch_resolution` (9), `xcii364_x86_madd_zero_trip`
  (5), `xcii253_x86_madd_decode` (2), `xcii245_zero_trip` (5), `xcii210_body` (2),
  `xcii221_reindex` (3): all pass.
- `cargo test --offline --no-fail-fast`: three tests fail — `checker_independence::
  the_checker_only_imports_expr_and_exact_int`, `xcii228_sealed_freeze::
  the_freeze_is_deterministic`, `xcii232_lint_gate::
  the_evidence_path_is_gated_on_allowed_with_reason_or_reported`.  All three were
  re-run with the working tree stashed at `HEAD` and fail identically there; they are
  pre-existing and outside the touched surface.  Nothing else fails.
- **ARM is byte-identical.** `emit` was rebuilt from the current `src/tools/emit.rs`
  and regenerated `.bench/s2n-bignum/arm/generic/bignum_madd.o` in `--mode answer`:
  `bytes=123653`, SHA-256
  `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05`,
  `cmp` identical to `.bench/xcii364/arm.madd.answer`.

### 20.7 What is and is not claimed

Claimed/measured: the general branch-resolution obligation with the authoritative
flag read-side; the four outcomes and their tests; the x86 inner-initial `jbe` resolved
on the certified not-taken edge; the unconditional `read RIP s12 = word (pc + 0x43)` and
the decoding of `init_s13`/`init_s14`; the exit `seqapply` cause (the open guarded
conservation obligation); the exact sizes, wall time and peak; ARM byte-identical.

Not claimed: an x86 `madd` answer, closure, a judge `OK`, a dependency-closed replay, a
full-candidate run, or **coverage 256** (still 255/898).  The emitter wiring is latent
because `assemble_madd_candidate` still refuses x86 upstream (unchanged); the measured
application is the scratch capture.  No commit, no push.

### 20.8 Files in this follow-up

- `src/tools/arith_derive/flags.rs` — `ConditionCode` (+ tests).
- `src/tools/arith_derive/branch.rs` — the branch-resolution obligation (+ tests).
- `src/tools/arith_derive/mod.rs` — `mod branch; pub use branch::*;`.
- `src/tools/emit.rs` — `decoded_padown_idiom_x86`, `decoded_padown_x86_branch`,
  `x86_padown_branch_resolution`, `X86_PADOWN_BRANCH_HELPERS`, x86 initial arm.
- `tests/xcii364_branch_resolution.rs` — the focused tests.
- `.bench/xcii364/branchoblig/`, `.bench/xcii364/s1probe/branchres/` — probes and the
  capped capture (git-ignored).
- `research/receipts/xcii364-x86-madd.md` — this section.

### 20.9 Diff at this HEAD

```
$ git --no-pager diff --stat
 src/tools/arith_derive/flags.rs | 185 ++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/mod.rs   |   2 +
 src/tools/emit.rs               | 214 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 3 files changed, 393 insertions(+), 8 deletions(-)
```

plus the two new files (386 and 191 lines).  No commit, no push.

## Repository-state correction (T11.63.6, 2026-12-09)

The "No commit, no push" lines above were true when written. They are not the
current repository state: the work in this receipt (through §20, T11.63.5) was
subsequently committed. The historical lines are left intact; this section
records the commit.

- Commit containing the work: `60141a7` — T11.63.5: add a generic x86
  branch-resolution obligation and resolve madd s13
- Full SHA: `60141a79cc022dbec65d60c06323b9c93b0a57b8`
- Branch at writing: `staging`; HEAD at writing: `60141a7`

This correction is itself uncommitted at the time of writing; regenerate the
state after committing with `tools/receipt_state.sh`.

---

## Correction (T11.65.7)

§20.2 (line 1299) names `BranchCertificate`. That name is historical: T11.65.7
renamed the input *proposal* to `BranchCandidate` and reserved `CheckedBranch`
for the bound result that `check_branch` mints from checked predicate evidence.
The §20.2 account of the obligation is unchanged in meaning; the trust-boundary
change is recorded in `research/receipts/xcii384-branch-trust-boundary.md`.
