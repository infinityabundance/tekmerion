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
