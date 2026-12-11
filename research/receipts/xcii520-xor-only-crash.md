# XCII.520 — the xor-only substitution crash: entry ghost, close shape, and the zeroing scan (T11.90.18, Piece C)

Task: T11.90.18 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

**Verdict up front: all 12 xor-only substitution variants now kernel-close —
`===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3` — with the
object's own conclusion.** The 12 are
`006 007 008 013 015 021 029 030 031 034 036 043`. The standard x86 `madd`
answer is byte-identical to the accepted artifact (`ac6c4c0e…`, 169177 B) and
still ADMITTED; all 50 schedule answers and all 38 address-build answers
(including the 22 kernel-checked ones) are byte-identical. **Only the 12
xor-only answers change**, exactly as the brief allows.

> **Correction of record.** The brief says the 12 all crash
> `X_GEN_TAC: invalid variable`, and that re-applying the XCII.495
> *entry-boundary* fix alone suffices. Measured, the entry-boundary fix alone
> closes **7** of the 12 and exposes the **second** XCII.495 defect
> (`Failure("dest_eq")`) on the other **5** (`007 021 030 034 043` — exactly the
> variants that also substitute the loop-head zeroing `xor r15,r15`). Closing
> all 12 required re-applying **both** XCII.495 parts (entry boundary *and* the
> shape-dispatch close) **and** teaching the pointer scan that `mov r,<zero>`
> zeroes. Each is gated on a decoded shape, not on the index, register or task.
> The staged measurement is recorded in §2 rather than hidden.

Everything below is from commands and files under `.bench/xcii520/`.

---

## 0. Resource record

```
$ free -g        # at the start of the kernel sweep
               total        used        free      shared  buff/cache   available
Mem:             125          59          60           0           5          65
Swap:            125         107          17
$ free -g        # after the sweep
               total        used        free      shared  buff/cache   available
Mem:             125          54          59           0          11          70
Swap:            125         114          11
$ df -h /mnt/1tb_kingston | tail -n 1
/dev/nvme1n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Availability gate: `65 GiB ≥ 3 × 3 G = 9 GiB`; disk `72 G ≥ 3 G`. Every kernel
run was one process at a time under `tools/cap.sh --timeout 2400 3G --` and the
inner `sealed_capture.sh --cap 3G --timeout 2400`. Peaks stayed around 450–620
MiB (`sampled_group_peak_rss_kb`), far below the 3 G cap; no cap fired, no OOM.
The pre-fix baseline emitter was built at HEAD (`dc3af0d`) in an ignored
worktree `.bench/wt520` (removed after the sweep); `.bench/` is git-ignored.
Nothing committed or pushed.

---

## 1. Reproduction — the exact `X_GEN_TAC` goal and the entry-boundary term

Pre-fix variant `006` (answer `d00e6156…`, 169234 B, byte-identical to the
XCII.505 restore) crashes with:

```
Stepping to state s7
ANSWER_EXCEPTION: Failure("X_GEN_TAC: invalid variable")
===TACTIC EXCEPTION===
Failure("X_GEN_TAC: invalid variable")
===RESIDUAL===
1 subgoal (1 total)

`forall p m n z x y a b c pc.
     ALL (nonoverlapping (z,8 * val p))
     [word pc,151; x,8 * val m; y,8 * val n]
     ==> ensures x86
         (\s. … bignum_from_memory (z,val p) s = c)
         (\s.
              read RIP s = word (pc + 140) /\
              bignum_from_memory (z,val p) s = lowdigits (a * b + c) (val p) /\
              (val m + val n <= val p
               ==> 2 EXP (64 * val p) * val (C_RETURN s) +
                   bignum_from_memory (z,val p) s =
                   a * b + c))
         (MAYCHANGE [RIP; R10; R11; R12; R13; R14; R15; RAX; RBP; RBX; RDI; RDX; RSI] ,,
          MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val p)])`
```

The crash is at the ghost introduction of the entry-boundary witness. The
pre-fix outer invariant already carries the **free** entry term
(`.bench/xcii520/answers/006.baseline.answer`):

```
… = c + nsum {…} (\k. bigdigit b (…) * bigdigit a (…)) + 2 EXP 64*h0 + l0 /\ c < 2 EXP (64 * p)
```

`h0`/`l0` are free in the applied invariant, so the body's
`GHOST_INTRO_TAC h0` / `GHOST_INTRO_TAC l0` (`X_GEN_TAC`) refuses because the
variable is already free. The same cause XCII.495 fixed for the address-build
variants (§XCII.495 §1.2). Artifact:
`.bench/xcii520/sealed/pre_006/verdict.transcript`.

---

## 2. Root cause — both XCII.495 parts were reverted, plus a zeroing fact

XCII.505 restored the xor-only proof text to keep its bytes identical to
`766e53b`, which reverted **two** XCII.495 fixes for non-address shapes and
left a third, independent gap:

1. **Entry-boundary gate** (`emit.rs`). The gate was
   `substituted_address || entry_words_zeroed_by_self_xor`. A xor-only variant
   that zeroes an entry word with `mov r,<zero>` fails the self-xor test, so
   the term is retained → `X_GEN_TAC`. (Same r13/r14 collision as XCII.495.)
2. **Shape-dispatch close** (`emit.rs`). The body / inner-initial conjunct
   selection was reverted to the positional `THENL` for non-address shapes. The
   5 variants that substitute the loop-head zeroing `xor r15,r15` (which is
   **7 bytes** as `mov r15,0`, shifting every later address) decode a
   postcondition order the positional arms mis-bind, leaving the terminal close
   on the wrong goal → `Failure("dest_eq")`.
3. **Pointer scan** (`positional.rs::derive_pointer_components_x86`). The
   setup scan treated a `mov r,<zero>` source as "not part of the pointer
   setup" and dropped the register from the tracked map. The loop-head clamp
   `cmovb rax, r15` then no longer sees `r15` as zero, so `rax` loses its
   decoded `Start` and the `lea [rcx+rax*8]` index is not recognised; the two
   operand pointers (`read R11 s0`, `read R12 s1`) are refused
   (`ROUTE_REASON reason=pointer-derivation-refused … no decoded pointer setup
   produced the operand load base r12`). This is the reason the 5 do not reach
   the product identity even after the close-shape fix.

Measured staging (each step is a full re-emit and kernel run; the digests are
in §4):

| stage | 006…036 (7, no loop-head substitution) | 007 021 030 034 043 (5, loop-head substituted) |
| --- | --- | --- |
| entry-boundary fix only (§3.1) | **CLOSED** (7/12) | `Failure("dest_eq")` (5/12) |
| + close-shape fix (§3.2) | CLOSED | smaller residual = the terminal product identity (accumulator gone) |
| + pointer-scan zeroing (§3.3) | CLOSED | **CLOSED** (12/12) |

---

## 3. The fix (three decoded-fact gates; no index, register, routine or task)

### 3.1 Entry boundary — re-apply the XCII.495 fix for the xor-only shape

`emit.rs` (`build_short`, the x86 `madd` branch). The typed `@0` tokens are
resolved through the role map (already present), and the term is dropped when
the decoded preamble zeroes the entry words **by either idiom**:

```rust
let self_xor = entry_registers.as_ref().is_some_and(|r| {
    arith_derive::entry_words_zeroed_by_self_xor(&steps, r)
});
let xor_only_substitution = entry_registers.as_ref().is_some_and(|r| {
    arith_derive::entry_words_zeroed_by_substitution(&steps, r)
});
outer_rel = outer_rel.with_zero_entry(
    substituted_address || self_xor || xor_only_substitution,
);
```

`positional.rs` adds `entry_words_zeroed_by_substitution` =
`entry_words_zeroed && !entry_words_zeroed_by_self_xor`: the entry words are
zeroed and at least one by the substitution's `mov r,<zero>` idiom. The
standard/schedule prologue is pure `xor r,r` and does **not** satisfy it; the
address shape is selected by `substituted_address` and already dropped the term.
Hence the standard/schedule/address answers keep the term decision they had.

### 3.2 Close shape — route the xor-only shape through the substituted close

`emit.rs` (`assemble_madd_candidate`). The xor-only shape is the decoded fact
`!decoded_two_operand_address && has_zeroing_move` (a `mov reg,<zero>` in the
stream). It is routed to the same shape-dispatch body / inner-initial close the
address rewrite already uses (XCII.519's guarded accumulator split + `ORELSE`
chain), and `answer_substituted_address` selects the fail-closed diagnostic
closing for it too. `positional.rs` adds `has_zeroing_move(steps)` — the
decoded mnemonic plus the parsed zero literal, no register named. The standard
and schedule streams carry no zeroing `mov`, so they keep the positional path
byte-for-byte; the address builds are already selected.

### 3.3 Pointer scan — recognise the zeroing `mov` in the setup

`positional.rs::derive_pointer_components_x86`. A `mov r,<zero>` now records the
tracked value as zero (the same decoded fact as the `xor r,r` arm), so the
`cmovb` clamp below it derives the clamp and the `lea` pointer as before. This
is gated on `!decoded_two_operand_address(steps)`, so the two-operand address
grammar (and its pinned bytes) is untouched.

### 3.4 Files changed

```
 src/tools/arith_derive/positional.rs | 128 +++++++++++++++++++++++++++++++++-
 src/tools/emit.rs                    |  50 +++++++++++++++++-----
 2 files changed, 167 insertions(+), 11 deletions(-)
```

`README`, `CHANGELOG`, `TODO`, the evidence/frozen tables and
`tests/tools_arith_derive.rs` are untouched; no test was weakened. Three tests
were added: `only_the_substituted_zeroing_is_the_xor_only_shape`,
`a_move_zeroed_loop_head_still_derives_the_pointer_components`, and the
existing coverage remains. The `research/axis-a/evidence-keys.csv` modification
predates this task and was not touched.

---

## 4. Digest comparison

Baseline: HEAD `dc3af0d` emitter rebuilt in `.bench/wt520` (the sweep
`.bench/xcii520/sweep_base.json` equals the committed `.bench/xcii519/sweep_new.json`
for every index — `diffs=[]`). New: the fixed emitter
(`.bench/xcii520/sweep_final.json`). Both swept by the same 100-variant runner
over the frozen XCII.464 inputs.

```
schedule_reordering:   total=50  changed=0
instruction_substitution: total=50  changed=12
  changed: [6, 7, 8, 13, 15, 21, 29, 30, 31, 34, 36, 43]   # exactly the 12 xor-only
  address-build changed: []                                # all 38, incl. the 22 checked
```

* **Standard x86 `madd` byte-identical:**
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169177 B),
  equal to `research/evidence/x86.bignum_madd/answer.answer`.
* **All 50 schedule answers byte-identical** (`changed=0`).
* **All 38 address-build answers byte-identical** — including the 22
  kernel-checked (`000 001 003 004 005 009 011 012 017 018 019 020 024 025 026
  028 035 040 044 046 047 049`), whose digests are unchanged.
* **Only the 12 xor-only answers change** (the change is the entry-term drop,
  the shape-dispatch close, and the derived pointer facts).

| idx | before sha256 | after sha256 | bytes |
|---|---|---|---|
| 006 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `1e7f92857f27e20fd498367346f49f3b1e2f13828f75ed7862a04a1d648c8cdb` | 169234->179473 |
| 007 | `5a89e25575e8ce3302c6565fe8d1f0284bdedb734e7a8d485ed151b9c4f9976b` | `8888620e19877ba091195c0cf1a22ce1ddf8f5b51714f42a14d45b84c3c30b85` | 168962->179473 |
| 008 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `1e7f92857f27e20fd498367346f49f3b1e2f13828f75ed7862a04a1d648c8cdb` | 169234->179473 |
| 013 | `f6bf4331d78caf89c63a21915c50d80fba21ae5cfb78fd42d54d347728fbe0c9` | `912f6d167050e0dccd06d5eaeadd773267672af57379bd75d30cbd2b73d0c99a` | 169234->179473 |
| 015 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `1e7f92857f27e20fd498367346f49f3b1e2f13828f75ed7862a04a1d648c8cdb` | 169234->179473 |
| 021 | `a3ce9cdebb120d1402c408eddf67a838bacc09aec1c463de8667ed594787a0cf` | `57a4ad55ca22352fcc7c6140b9c5f7e744f99985e501b1cecfdb955cce89eb69` | 168905->179473 |
| 029 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `1e7f92857f27e20fd498367346f49f3b1e2f13828f75ed7862a04a1d648c8cdb` | 169234->179473 |
| 030 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` | `a54bbaac7000b9c9d89db51ef8210a43afb20add8981741c896905f14f70b992` | 168962->179473 |
| 031 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `1e7f92857f27e20fd498367346f49f3b1e2f13828f75ed7862a04a1d648c8cdb` | 169234->179473 |
| 034 | `6c96d0916664216b66b57232a846d78d595ca959c538b293a83f0c7a90037508` | `a54bbaac7000b9c9d89db51ef8210a43afb20add8981741c896905f14f70b992` | 168905->179473 |
| 036 | `f0d3797054e9303f4c14e21df2cf409b16011bc169988319686437b08b786c91` | `694db5fe9977ce9b1ee330f3512a37982ba25336ba3d8063808a63907e392a09` | 169234->179473 |
| 043 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` | `a54bbaac7000b9c9d89db51ef8210a43afb20add8981741c896905f14f70b992` | 168962->179473 |

The answers grow to the address-build size (179473 B) because the xor-only
shape now takes the same shape-dispatch close that prints the accumulator arm
and the shape chain (§3.2); the arithmetic is unchanged.

---

## 5. Kernel verdicts (sequential, `3G`, `--timeout 2400`, one at a time)

Invocation (fresh workdir per run, from `.bench/xcii520/run12final.sh`):

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii520/answers/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii520/sealed/final_NNN
```

**Rate: 12/12 close fully** (`===CLOSED===`, `status=checked`, `hyp=0`,
`frees=0`, `axiom_mask=1,2,3`), no tactic exception, no `X_GEN_TAC`, no
`dest_eq`.

| idx | verdict | conclusion_sha256 | object_sha256 |
| --- | --- | --- | --- |
| 006 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `11d7c66c1cfff6508a33a40cc0ab17603e5bf88b4cb2997e32334a63fc4372a3` | `bd6cf677e3f7720a6d1211a1800c81e52e1fb53a6a6f850db760cb0fc1c5eabf` |
| 007 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `5f35f3822d7df742e04d2cb5c8375bfcc86182e53f2b4496e1b9954ed26b2759` | `ff4a47ebeed251012af1015973156f48d7fcb4333fe629c4e9b0811b5be2a84b` |
| 008 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `11d7c66c1cfff6508a33a40cc0ab17603e5bf88b4cb2997e32334a63fc4372a3` | `3a818e17ef7a8d0d71921c1b8763785cbd60f5440c7a77cfad38416f0f6701ec` |
| 013 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `9c87754c5c42b89136f6ef8526dff5a6db8e4242916e319c16e2673a67a52f6b` | `aa6c35db62453952b5f8f02f115dadfcc0f3162bfe6e43603806af950cc2c887` |
| 015 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `11d7c66c1cfff6508a33a40cc0ab17603e5bf88b4cb2997e32334a63fc4372a3` | `d6bcbbd72ea120139ca81adb771dfa62874b57a5027c3439e9f79e9841aaccb3` |
| 021 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `b3c213621e2be7f5b39bae76cfe6b4b091e25700f0c12d4e840a79b8f153eea7` | `0dc90b633b5804cd92be0bbb13a319acdd93c1e08a69307ccad10d98d7150f53` |
| 029 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `11d7c66c1cfff6508a33a40cc0ab17603e5bf88b4cb2997e32334a63fc4372a3` | `e624943c06e3e135b6e19554c1d2126d97c3d19cc42655b2105ef1e89b4a856d` |
| 030 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `9c87754c5c42b89136f6ef8526dff5a6db8e4242916e319c16e2673a67a52f6b` | `94ed86fb2b8c9693c208c55f16df124cb171b2ab23c4f487cd878808a4733c26` |
| 031 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `11d7c66c1cfff6508a33a40cc0ab17603e5bf88b4cb2997e32334a63fc4372a3` | `3842fe0eb35355a75bbfd5d4cce66d320c9705c34fff4e71fe6254923315dfc2` |
| 034 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `9c87754c5c42b89136f6ef8526dff5a6db8e4242916e319c16e2673a67a52f6b` | `3e361595471e854fd620e946d69cf8a35dc2770f13aea3e14526e4b2550d5753` |
| 036 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `5f35f3822d7df742e04d2cb5c8375bfcc86182e53f2b4496e1b9954ed26b2759` | `95a54e4265cfb37ad038f36c756ae3989bd99d5d1899e5ede7c24a941df8d3ca` |
| 043 | `status=checked hyp=0 frees=0 axiom_mask=1,2,3` | `9c87754c5c42b89136f6ef8526dff5a6db8e4242916e319c16e2673a67a52f6b` | `5d3311a305d3cae63898c43eb8287a18c869409712a389f494ee8eee923310fb` |

The sealed `adjudicate` still reports `ConclusionMismatch` (`expected
00dd0e49… [the standard object's statement] found <object-specific>`) for every
substituted object, because the evidence binding is keyed to the **standard**
task/object, which a byte-mutated `.text` cannot carry. The kernel verdict
(`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`) is the accepted
evidence here (same convention as XCII.519 §5).

**Control — the standard and a checked address variant are unchanged:**

```
$ … sealed_capture.sh … --answer .bench/xcii520/x86.madd.final.answer … \
    --workdir .bench/xcii520/sealed/final_std
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ … sealed_capture.sh … instruction_substitution_000 … \
    --answer .bench/xcii520/answers/000.answer … --workdir .bench/xcii520/sealed/final_000
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=9c385de55ccbd76c3fb31f1195f9b95f4f412a546b81c5d0e7b93674d491e5cf hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=854848715f36b2ca6c599b3b8b873cd19564c9113a12d89f18fc6e38de770d53
```

Variant `000`'s answer digest is `5c98b5f204595976c2c275e762fee0356e351d029b8944c0fb03a8f0f733810d`
(181401 B), identical to XCII.519's checked answer.

---

## 6. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 913 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=2448269 rc=0 sampled_group_peak_rss_kb=1536812 max_process_vmhwm_kb=1708640

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=2449755 rc=0 sampled_group_peak_rss_kb=5874508 max_process_vmhwm_kb=3451300

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.12s
cap.sh: group=2452636 rc=0 sampled_group_peak_rss_kb=2827764 max_process_vmhwm_kb=960000
```

The library suite is 913 passed (911 XCII.519 baseline + the two new tests); the
tools suite is 171 passed. Clippy is clean. `emit.rs`
`backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag`
also passes (the standard answer is unchanged).

---

## 7. Boundary and honest interpretation

* **All 12 xor-only variants now close** with `status=checked`, `hyp=0`,
  `frees=0`, `axiom_mask=1,2,3`. This is a mutation-variant robustness result
  (the objects are the frozen XCII.464 substituted objects), not independent
  synthesis; the checked conclusions are the objects' own statements, keyed
  per object.
* **The boundary is exact.** Standard `ac6c4c0e…` byte-identical; all 50
  schedule and all 38 address-build answers (incl. the 22 checked) unchanged;
  only the 12 xor-only answers change (§4).
* **The brief's premise was partially incomplete, recorded not hidden.** The
  entry-boundary fix alone closes 7 and exposes the second XCII.495 defect on
  the 5 loop-head-substituted variants (§2). Those 5 additionally need the
  shape-dispatch close and the pointer-scan zeroing. All three gates are
  decoded facts (zeroing idiom / zeroing-move presence / address-rewrite
  absence), naming no index, register, routine or task.
* **The 16 address-build residual variants are deliberately untouched.** The
  pointer-scan zeroing recognition is gated on `!decoded_two_operand_address`,
  so the 16 (not in the 22 checked) keep their XCII.519 bytes; extending the
  pointer scan to them is XCII.519 §7's named next step, not this task.
* **The `ConclusionMismatch` refusal is the evidence binding, not the proof.**
  The kernel closes with the object's own conclusion; the adjudicator is keyed
  to the standard object's statement, exactly as for the XCII.519 checked
  address variants.

---

## 8. Working tree

```
$ git --no-optional-locks status --short
 M research/axis-a/evidence-keys.csv
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
?? research/receipts/xcii520-xor-only-crash.md
```

`research/axis-a/evidence-keys.csv` was already modified before this task and
was not touched. The task changed only `src/tools/emit.rs` and
`src/tools/arith_derive/positional.rs` plus this new untracked receipt; every
artifact and the pre-fix baseline worktree live under the git-ignored
`.bench/xcii520/`. Nothing was committed or pushed.
