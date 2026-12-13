# XCII.570 — the x86 fixed-width Montgomery close (`x86.bignum_demont_p256_alt`)

Task: **T11.96.13**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `8ef50e1` (`T11.96.7`). The branch was not switched, no commit, push or tag
was created. The tracked tree was clean at the start; at the end it holds only
`src/tools/emit.rs` and this receipt. `.bench/xcii570/**` is git-ignored scratch.

Files written: `src/tools/emit.rs` (the decoded `neg`/`cmov` detector and the
per-step x86 simulation) and this receipt.

## 0. Resource record

Before any run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          34          76           0          15          91
Swap:            125          42          82
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T   43G  97% /mnt/1tb_kingston
```

91 GB available (≥ 30 GB), 43 GB disk (≥ 5 GB). One HOL process at a time; every
target run was `tools/cap.sh --timeout 600 6G`. Peak group RSS was 313 MB
(run 1) and 316 MB (run 2), far under the 6 G cap. No cap fired.

**Target runs:** two substantive kernel runs (below), plus one invocation that
failed before the kernel started because `--workdir` was passed relative and the
driver `cd`s into it (`sealed.exe` path doubled, `rc=127`, no HOL process). That
invocation is not counted as a run.

## 1. Diagnosis — from the emitted answer and the decode

### 1.1 The decoded object

`.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o` (sha256
`09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766`, 1280 B),
query sha256 `b974b1244c64bc3b0d60a4f9a965fa3fe31103d9737d0352cad4573cecf27f79`.
`objdump -d` over the span before the `ret` (`executed = 59`, exit `pc+0xbe`):

```
1 endbr64   16 mov    1 movabs   8 mul    8 add
8 adc       6 sbb    2 sub      7 neg    3 inc
```

The fold multiplies by `2^32` (`movabs $0x100000000,%rcx`) and by the negated
inverse `0 - 2^32` (`neg %rcx; inc %rcx`), catches the borrow with
`sbb %r,%r; neg %r`, and subtracts the negated carry with `sub %rsi,%rdx`. There
is **no `umulh` and no `mulx`**, so `decode_mont_multiplier_fold` (which needs one
paired `umulh` per `mul`) returns `None` and the generic accumulator close is the
right one; `decode_mont_shift_fold` also returns `None` (the slice has carry
arithmetic). The modulus, limbs and factor are the parsed query values.

### 1.2 Attempt 1 — the `_tmc` exec-constructor mismatch

The spec precondition is `bytes_loaded s (word pc) (BUTLAST …_tmc)`.
`X86_MK_EXEC_RULE …_tmc` builds decode theorems keyed on `bytes_loaded … …_tmc`
(the untrimmed name), so `X86_CONV` cannot find a matching hypothesis. Verbatim
(run 2, attempt 1, `.bench/xcii570/capture-x86-retry/verdict.attempt1.transcript`):

```
Failed after (user) CPU time of 5.79999999957e-05: Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_demont_p256_alt_tmc` from ths")
ANSWER_EXCEPTION: Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_demont_p256_alt_tmc` from ths")
```

This is the constructor mismatch recorded in XCII.555 §4. It aborts before any
proof search. It is a *trimmed-constant* mismatch, not a tactic error: the fix is
to build the exec rule through `X86_TRIM_EXEC_RULE`, i.e.
`X86_MK_CORE_EXEC_RULE …_tmc`. The emitted tactic names only the symbolic exec
constant, so it is agnostic to which constructor produced it.

### 1.3 Attempt 2 — the close, not the stepping, was what failed

The previous constructor (XCII.555) then emitted
`X86_ACCSTEPS_TAC … (1--59) (1--59)`. Under `X86_MK_CORE_EXEC_RULE` the kernel
transcript shows a `Stepping to state s<n>` line for **every** step up to `s59`
(60 lines including the initial state) before raising:

```
Stepping to state s59
CPU time (user): 0.01679
… (close-stage timings) …
ANSWER_EXCEPTION: Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)
`forall z x a pc. … ensures x86 … bytes_loaded s (word pc) (BUTLAST bignum_demont_p256_alt_tmc) …`
```

`e` reverts the goal stack when the tactic raises, so the printed residual is the
*original* goal even though the simulation had advanced. The failure is in the
post-simulation arithmetic close: `X86_ACCSTEPS_TAC` accumulates each step with
`ACCUMULATE_ARITH_TAC`, but the `_alt` fold subtracts a *negated* register
(`sub x,(neg y)`). That form is not recognised as an add, so the carry facts
around the seven `neg` steps are left in `word_neg` shape and
`DECARRY_RULE`/`REAL_INTEGER_TAC` cannot consume them → `NO_TAC`.

**Named cause.** The generic x86 accumulator simulation does not handle the
`neg`-shaped accumulator steps; the terminal store/return need no special step
(the 59-step slice ends before the `ret`, and `ENSURES_FINAL_STATE_TAC` handles
`pc+0xbe`). This is exactly the hand proof's `word_sub x (word_neg y)` rewrite
plus the final `WORD_NEG_NEG`. No `cmov` occurs in this object; the detector
below covers it for other decoded folds.

## 2. The close — keyed on the decoded pattern, no task id or modulus template

`src/tools/emit.rs` changes (93 insertions, 1 deletion):

* `MontReductionPlan` gains `x86_neg` and `x86_cmov`, the number of `neg`/`negs`
  and `cmov*` mnemonics in the **performed slice** (addresses `< exit` only).
  They are read from the decoded object, never from the task id.
* `mont_reduction_simulation` keeps `ARM_ACCSTEPS_TAC` for ARM and keeps the bulk
  `X86_ACCSTEPS_TAC {exec} (1--{n}) (1--{n})` for an x86 fold with **no**
  `neg`/`cmov`. When either count is non-zero it emits the per-step loop the
  hand proofs use:

  ```
  MAP_EVERY (fun n ->
    X86_STEPS_TAC {exec} [n] THEN
    RULE_ASSUM_TAC(REWRITE_RULE[WORD_RULE
     `word_sub x (word_neg y):int64 = word_add x y`]) THEN
    TRY(ACCUMULATE_ARITH_TAC("s"^string_of_int n)))
   (1--{n}) THEN
  RULE_ASSUM_TAC(REWRITE_RULE[WORD_NEG_NEG])
  ```

  `word_sub x (word_neg y) = word_add x y` and `word_neg (word_neg x) = x` are
  unconditional `int64` identities, so nothing modulus- or routine-specific is
  introduced. `ACCUMULATE_ARITH_TAC` stays `TRY`-guarded, so a non-arithmetic
  (e.g. `cmov`) step is inert.
* `build_mont_reduction_x86` reports `uses_neg = plan.x86_neg > 0` (the log line;
  the tactic itself is unaffected).
* A unit test `x86_neg_fold_uses_the_per_step_accumulator_loop` pins the three
  cases (`neg` → per-step, `cmov` → per-step, neither → bulk).

The arithmetic close is unchanged: `MATCH_MP_TAC(TAUT …)`, `MOD_UNIQUE`,
`INVERSE_MOD_RMUL_EQ`, then `ACCUMULATOR_POP_ASSUM_LIST(… DECARRY_RULE)` and
`BOUNDER_TAC`/`REAL_INTEGER_TAC` — the same close the hand proof uses (with
`TAUT` in place of `MESON`, so the answer still has no `MESON`).

Emitted artefacts (deterministic re-emission):

| artefact | before (XCII.555) | after |
|---|---|---|
| `--mode partial` | `35a273df…`, 1685 B | **`510cfb04d064cf27dd6bee4f58c42af1ab4760615d6de7d7da15dcd730147f14`**, 1891 B |
| `--mode answer` | `5d71fd4a…`, 1848 B | **`bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`**, 2054 B |

The `--mode answer` file is the one fed to the kernel below.

## 3. Kernel result

Environment: `tools/sealed_capture.sh`, stamp3 kernel `.bench/hol-light-stamp3`,
genuine replay prelude `.bench/xcii34/gen` (`x25_prelude_x86.cmx` sha256
`8c775dd4…`, source `96231f2a…`; `x25_defs.cmx` sha256 `e78b3c4b…`, source
`c827a131…`), machine code from `define_from_elf` of the object, upstream proof
`reachable=no read=no`. Both runs were `tools/cap.sh --timeout 600 6G`.

### 3.1 Run 1 — explicit trimmed-exec constructor (1 kernel run)

```
$ tools/cap.sh --timeout 600 6G -- tools/sealed_capture.sh \
    --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT --arch x86 \
    --statement …/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt \
    --library-dir …/.bench/xcii34/gen \
    --answer …/.bench/xcii570/p256alt.answer \
    --object …/.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600 \
    --workdir …/.bench/xcii570/capture-x86
```

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_ALT_CORRECT conclusion_sha256=daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2371086 rc=0 sampled_group_peak_rss_kb=313528 max_process_vmhwm_kb=313528
...
CheckedVerdict theorem=BIGNUM_DEMONT_P256_ALT_CORRECT conclusion_sha256=daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578 answer_sha256=bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 object_sha256=09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

### 3.2 Run 2 — default `_tmc` path with the structural retry (2 kernel runs: one instant abort + one close)

Same invocation **without** `--exec-ctor`, so the driver takes the documented
route: first transcript fails on the `_tmc` mismatch (§1.2), then it rebuilds
with `X86_MK_CORE_EXEC_RULE` and reruns. Verbatim:

```
Failed after (user) CPU time of 5.79999999957e-05: Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_demont_p256_alt_tmc` from ths")
ANSWER_EXCEPTION: Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_demont_p256_alt_tmc` from ths")
sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_ALT_CORRECT conclusion_sha256=daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766
===RESIDUAL===
===CLOSED===
===END===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Both runs give `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`
(the standard `[ETA_AX; SELECT_AX; INFINITY_AX]`), `conclusion_sha256` equal to
the manifest's expected statement `daec79b7…`, and `object_sha256` equal to the
sealed object `09790b96…`. The full 59-step simulation completed (60
`Stepping to state` lines) and the goal stack is empty.

## 4. Non-regression (verbatim)

* **Standard x86 madd.** `target/debug/emit_x86 --task
  x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` →
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**.
* **The ARM `demont` emissions** are byte-identical to the recorded goldens
  (`TEKMERION_PARTIAL=1 … --mode partial`, `--spent` for the held-out ids):

  ```
  p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638
  p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40
  sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7
  p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7
  ```

  (`p256`, `p256k1`, `sm2` are the three arithmetic folds named in the task;
  `p521` is included and also matches the XCII.561 golden.)
* **The 100 development sweep answers** (pre-change release emitter as control,
  then post-change debug emitter), compared byte-for-byte to
  `.bench/xcii464/answer`:

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```

  Both the pre-change release run and the post-change run are 100/100 identical.
* **Tests.** `cargo test --offline --lib arith` → `342 passed; 0 failed`.
  `cargo test --offline --lib constructive_shape_tests` → `18 passed; 0 failed`,
  including `x86_neg_fold_uses_the_per_step_accumulator_loop`.
* **Clippy.** `cargo clippy --offline --lib --bins -- -D warnings` and
  `cargo clippy --offline --all-targets -- -D warnings` both `rc=0`, no warnings.

All cargo/HOL runs went through `tools/cap.sh` (≤ 8 G for cargo, 6 G / 600 s for
the kernel).

## 5. Exposure

`research/axis-a/construction-exposure.json` records this exact task with:

```
"human_proof_consulted": "unknown",
"exposure_class": "unknown",
"kernel_checked_by_constructor": false
```

The constructor now closes the object, but **the exposure stays `unknown`**. It
is not clean: nothing here shows that the human proof did or did not inform the
constructor, and the object's algorithm is the development-exposed
`montgomery_reduction` family. This receipt upgrades only the
*checked* status of the constructor's output; it does not change the exposure
class, and no sealed-census result is claimed.

## 6. Boundary and non-claims

* The close is a **general x86 fixed-width Montgomery simulation**, keyed on the
  decoded mnemonic mix (`neg`/`cmov`), the parsed limb count and the parsed
  modulus/factor. It contains no task id and no modulus-specific tactic.
* Only `x86.bignum_demont_p256_alt` was kernel-checked. The other x86 `demont*`
  objects were decoded for the instruction census but not run: `p256`/`p384`
  (`mulx`/`adcx`/`adox`), `p384_alt` (`mul`/`adc`/`sbb`, no `neg`), `p521`
  (`shrd`/`shl`), `p256k1` (`imul`), `sm2` (`sbb`/`sub`/shifts), and the generic
  `demont` (a loop, refused by name). Whether the generic accumulator close
  instantiates for those is not claimed here.
* `cmov` is detected structurally and routed to the per-step simulation, but no
  in-scope `demont` object contains one, so that branch is not exercised by a
  kernel close in this task.
* The `_tmc` handling demonstrated is the driver's structural retry
  (`X86_MK_EXEC_RULE` → `X86_MK_CORE_EXEC_RULE`); the emitter's tactic names the
  exec constant symbolically and is independent of that choice.
* No `MachineSemanticCertified`, no benchmark row, no `CheckedVerdict` beyond the
  `x86.bignum_demont_p256_alt` lines above.

## 7. Reproduction

```sh
# emit (partial and answer; deterministic)
target/debug/emit_x86 \
  --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT \
  --query research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt \
  --object .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o \
  --theorem BIGNUM_DEMONT_P256_ALT_CORRECT --mode answer \
  --out .bench/xcii570/p256alt.answer

# kernel check (one run; 6 G / 600 s); add --exec-ctor X86_MK_CORE_EXEC_RULE
# to skip the tried-and-failed first constructor outright
tools/cap.sh --timeout 600 6G -- tools/sealed_capture.sh \
  --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT --arch x86 \
  --statement research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --answer .bench/xcii570/p256alt.answer \
  --object .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o \
  --cap 6G --timeout 600 --workdir "$PWD/.bench/xcii570/capture-x86"
```

(The `--workdir` must be absolute; the driver `cd`s into it.)

## 8. Working tree

```
$ git --no-pager status --short
 M src/tools/emit.rs
?? research/receipts/xcii570-x86-montgomery.md
```

`.bench/xcii570/**` is git-ignored scratch and is not part of the change.
