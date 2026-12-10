# XCII.436 — the x86 operand pointers are derived; the body preserves them and leaves only the product bridge

## 1. Status

**Partial, fail-closed, not a CheckedVerdict.** The x86 `madd` inner invariant
now carries **both decoded operand-pointer facts** (`R11`, `R12`), derived from
the decoded address shapes. The inner-body split preserves them: the sealed run
`sealed2` leaves the body's **product bridge** (`exists plo hp …`) as one
residual, no longer the body obligation. The **inner-initialisation** close did
not discharge the two new pointer conjuncts in the measured run, and the
post-fix attempt (`sealed8`) **fired the 12G cap** during a context-wide
`ARITH_TAC`. Per the brief the eighth HOL invocation is the stop condition, so
the post-cap, context-light init fix is in the worktree but **not re-measured**.

The measured residual from `.bench/xcii436/sealed2/verdict.transcript` is
`2 subgoals (2 total)`. Its first goal — the body's product bridge — is:

```
`exists plo hp k1 k2 a13 a14 a15.
     18446744073709551616 = 2 EXP 64 /\
     340282366920938463463374607431768211456 =
     18446744073709551616 * 18446744073709551616 /\
     6277101735386680763835789423207666416102355444464034512896 =
     340282366920938463463374607431768211456 * 18446744073709551616 /\
     a13 +
     18446744073709551616 * a14 +
     340282366920938463463374607431768211456 * a15 =
     18446744073709551616 * h0 + l0 /\
     plo + 18446744073709551616 * hp =
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
     (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) /\
     a13 + plo = val sum_s4 + 18446744073709551616 * k1 /\
     a14 + hp + k1 = val sum_s5 + 18446744073709551616 * k2 /\
     a15 + k2 =
     val sum_s6 +
     18446744073709551616 *
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

The second goal is the inner-initialisation conjunction (the eight leaves of
§6), so the residual is **2**, not the fallback's 1. No `CheckedVerdict`, no
`hyp=0`, nothing is claimed closed.

## 2. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          23           0          63          85
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  106G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
x86 library `.bench/xcii34/gen`, the frozen statement
`.bench/xcii339/x86madd/query.txt` and the object
`.bench/s2n-bignum/x86/generic/bignum_madd.o` were reused. Artefacts were
written only under `.bench/xcii436/`. Every allocating command ran through
`tools/cap.sh`; the sealed unit under `12G`, the builds/tests under `8G`.

## 3. The decoded shape

`objdump -d --no-show-raw-insn -M intel` (addresses are the trimmed-code
offsets, i.e. objdump minus the four-byte `endbr64`):

```
 1e: xor    r15,r15
 21: inc    r10
 24: mov    rax,r10
 27: sub    rax,r8
 2a: cmovb  rax,r15
 2e: mov    rbx,rbp
 31: cmp    r10,rbp
 34: cmovb  rbx,r10
 38: mov    rdx,r10
 3b: sub    rdx,rbx
 3e: sub    rbx,rax
 41: jbe    6b
 43: lea    r12,[rcx+rax*8]
 47: lea    r11,[r9+rdx*8-0x8]
 4c: mov    rax,QWORD PTR [r11+rbx*8]
 50: mul    QWORD PTR [r12]
 54: add    r12,0x8
 58: add    r13,rax
 5b: adc    r14,rdx
 5e: adc    r15,0x0
 62: dec    rbx
 65: jne    4c
```

The role map decodes the C-argument ABI (`C_ARGUMENTS [p; z; m; x; n; y]`):
`rcx` holds `word x`, `r9` holds `word y`, `r10` is the outer counter, `rdx`
(or its copy `rbp`) holds `word m`, `r8` holds `word n`.

## 4. The x86 decoder

`derive_pointer_components` (`src/tools/arith_derive/positional.rs`) now
dispatches on the **decoded address shape** (`lea`/`cmovb`/`qword ptr`, never a
routine or a fixed register) to
`derive_pointer_components_x86`. The ARM `ldr`/`lsl`/`csel` body is unchanged
(`derive_pointer_components_arm`, byte-for-byte).

The setup is tracked symbolically in the existing `Tracked` vocabulary
(`Affine`, `Stop`, `Start`, `SuccessorMinusStop`, plus the x86-only
`StartCandidate`):

* `xor r,r` sets zero; `inc c` adds one to the tracked counter;
* `mov d,s` copies; `sub d,n` with `n` the bound-`n` register makes a
  `StartCandidate` when `d` is the counter copy; `cmovb d,zero` clamps it to
  `Start`;
* `mov d,<m register>; cmp counter,<m register>; cmovb d,counter` makes `Stop`;
* `sub d,<Stop>` with `d` the counter copy makes `SuccessorMinusStop`;
* `lea d,[base+index*8]` records the base, the offset class and the
  displacement (in limbs).

The inner body collects exactly one `mov reg, qword ptr [base+index*8]` and one
`mul|imul qword ptr [base]`, and requires a one-limb `add base,0x8`
post-increment for the base-only load. A shape outside this is
`LoweringRefusal::UnderivablePointer`; measured route reason with the derivation
active (no refusal line):

```
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [r12]
ROUTE_REASON reason=madd-answer bytes=98087 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
```

## 5. The mapping, confirmed from the decoded data

The decoded component order is load order:

* `R11`: base `r9` (`word y`), `PointerOffset::SuccessorMinusStop`,
  `adjust = -1` (the `lea` `-0x8`), `load_index = Some("rbx")` (the decrementing
  inner counter);
* `R12`: base `rcx` (`word x`), `PointerOffset::StopMinusProgress`,
  `adjust = 0`, no load index (the `add r12,0x8` post-increment).

This is exactly the mapping proposed in the brief, and it is derived, not
spelled: the unit test renames the address registers and the facts follow.

## 6. The inner invariant carries both facts

The generated invariant now contains (verbatim from
`.bench/xcii436/x86.candidate.answer`):

```
(read R11 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8))) /\
 read R12 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1)))))
```

## 7. The inner body: six leaves, one pointer arm

A diagnostic build (`.bench/xcii436/sealed3`) printed the exact post-simulation
leaves of the x86 body split; there are **six**:

```
1  val sum_s4 + …                                   (accumulator)
2  forall t. t < … ==> c4 t = 0                     (c4)
3  i' <= MIN (i + 1) m - ((i + 1) - n)              (progress bound)
4  word_add (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))) (word 8)
     = word_add (word x) (word (8 * (MIN (i + 1) m - i')))   (x pointer successor)
5  word_sub (word (i' + 1)) (word 1) = word i'      (counter)
6  (i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0 (modulo flag)
```

The counter-indexed `R11` fact is progress-independent and is simplified away
by the frame, exactly as the ARM `x15` fact is. The `x` successor is closed by
the same successor identity the ARM arm uses, so the x86 split is
`[accumulator; c4; bound; ptr; word_sub; modulo]` (six arms).

Measured: in `sealed2` (`.bench/xcii436/x86.pointers2.answer`,
`sha256=13baec37140374944b31ba8884e407fc397ac1575d8aa51bf4efc2c5a31d32bb`) the
body leaves only the accumulator existential (the §1 quote) — the pointer fact
is preserved by the kernel. The emission is fail-closed: every arm is
`TRY`-guarded and a `THENL` arity mismatch reverts to the body obligation.

## 8. The inner initialisation: eight leaves, the cap

The same diagnostic showed the inner-initialisation close operates on **eight**
leaves: the existing six (`word_add (word i) (word 1) = word (i+1)`, the
zero-sum, the `c4` `t<0` fact, the `h0`/`l0` bounds, and the `INNER_INIT_RBX`
clamp word) **plus** the two pointer facts at positions 6 (`R11`) and 7 (`R12`).

A first version of the two new arms used `ARITH_TAC`/`ASM_ARITH_TAC` on the
initialisation goal. That goal carries the whole decoded conservation, and the
arithmetic search over it exhausted the address-space cap on the eighth HOL
invocation:

```
Fatal error: allocation failure during minor GC
cap.sh: group=1674648 rc=134 sampled_group_peak_rss_kb=12316784 max_process_vmhwm_kb=12316784
```

(the kernel process hit the `12G` `RLIMIT_AS`; this is the **`capped`** result,
not a retry).

The post-cap fix — in the worktree, **not re-measured** — removes every
context-wide arithmetic search from the two arms and replaces it with
parse-time lemmas and closed rules only: `MIN_LE_LEFT` (`MIN a b <= a`),
`MADD_VAL_CMOVB_SUB` (the forward `cmovb` difference), `MADD_VAL_CSEL_MIN`,
`MATCH_ACCEPT_TAC (ARITH_RULE `2 EXP 64 - 8 = 18446744073709551608`)`, and
`REWRITE_TAC[LT_NZ]` before the `ASSUME`. A failing arm leaves the initialisation
conjunction (residual 2), never a crash or a false closure. The candidate
`.bench/xcii436/x86.candidate.answer` (`sha256=a6e09c0ea0d80f99e405d8401605cc1325e531293c6455dfb8e32570983d63bc`,
138239 B) carries this fix; it has not been sealed.

## 9. Which bridge premise remains

The remaining goal is the `NESTED_PASS_STEP` premise set (§1). The premise that
the product bridge must discharge is

```
plo + 18446744073709551616 * hp =
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
     (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))
```

The decoded `mulq` pair (`mullo_s2`/`mulhi_s2`) is one product at the current
pass, while this `nsum` is over the whole prefix; joining them needs the
`NSUM_APPEND_ONE` split at the last term and the instantiation
`x = val (bigdigit b …)`, `y = val (bigdigit a …)` in `NESTED_PRODUCT_BRIDGE`.
The pointers are now present (so in particular the `read R12 s = word_add (word x) …`
fact needed to identify the `mul` address with `bigdigit a` is in the
invariant), but the bridge itself was not attempted before the HOL budget was
exhausted. The other premises (`a13 + B*a14 + B²*a15 = B*h0 + l0`,
`a13 + plo = val sum_s4 + B*k1`, etc.) are the accumulator window the pass
step already exposes.

## 10. Unit tests and controls

Three new library tests (`positional::xcii436_tests`):

```
$ tools/cap.sh 8G -- cargo test --offline --lib xcii436
running 3 tests
test tools::arith_derive::positional::xcii436_tests::the_x86_pointer_components_are_derived_from_the_decoded_address_modes ... ok
test tools::arith_derive::positional::xcii436_tests::the_x86_pointer_derivation_follows_the_decoded_registers ... ok
test tools::arith_derive::positional::xcii436_tests::an_undecodable_x86_pointer_setup_is_refused ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 862 filtered out; finished in 0.00s
```

Full library and derivation suites (the 862 pre-existing tests plus the 3 new):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1705916 rc=0 sampled_group_peak_rss_kb=2990132 max_process_vmhwm_kb=3098744
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.59s
cap.sh: group=1707410 rc=0 sampled_group_peak_rss_kb=5849000 max_process_vmhwm_kb=3455248
```

ARM byte-identity:

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii436/arm.final.answer
wrote .bench/xcii436/arm.final.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ wc -c .bench/xcii436/arm.final.answer
123568 .bench/xcii436/arm.final.answer
$ sha256sum .bench/xcii436/arm.final.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii436/arm.final.answer
```

`tools/check_kernel_library.sh` was **not run**: it starts the stamped HOL
image (`cat script | hol.sh`), which would be a ninth HOL invocation. It is
recorded as not run, not as passing.

HOL invocation ledger (budget 8): `sealed1`, `sealed2`, `sealed3`, `sealed4`,
`sealed5` (capped), `debug_arms` (typed), `debug_arms` (corrected), `sealed8`
(capped). After `sealed8` the stop condition applies.

## 11. What is claimed / not claimed

**Claimed.** `derive_pointer_components` decodes the x86 Intel-form setup and
the two inner operand loads (gated on the decoded shapes, no routine/register
name), and returns `R11 → SuccessorMinusStop(-1, rbx)` / `R12 →
StopMinusProgress(0)` for the reference. The inner invariant carries both facts.
The inner-body split is six leaves with one pointer-successor arm, and in the
measured `sealed2` run the body leaves only the product bridge (`exists plo …`),
i.e. the pointer fact is kernel-preserved. The initialisation conjunction has
eight leaves and the two new pointer conjuncts are identified by name. ARM is
byte-identical (`3bee1769…`, 123568 B); 865 library tests and 33
`tools_derive` tests pass. The post-cap initialisation arms use no
context-wide arithmetic.

**Not claimed.** A `CheckedVerdict`, `hyp=0`, a `1` residual, or the fallback
("residual 1, product bridge alone"). The measured residual is **2** (the
product bridge and the inner initialisation); the post-cap fix that should
remove the second was not re-measured because the eighth HOL invocation fired
the 12G cap. The product bridge is not discharged. `tools/check_kernel_library.sh`
was not run (it would exceed the 8-HOL budget).

## 12. Files changed and git state

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
?? research/receipts/xcii436-x86-pointers.md
$ git --no-pager diff --stat
 src/tools/arith_derive/eliminate.rs  |  22 ++
 src/tools/arith_derive/positional.rs | 624 +++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs                    |  94 ++++++++-
 3 files changed, 739 insertions(+), 1 deletion(-)
```

* `src/tools/arith_derive/eliminate.rs` — two `pub(crate)` wrappers
  (`parse_x86_memory_full`, `parse_x86_lea_full`) exposing the existing x86
  address parser with its displacement; no behaviour change.
* `src/tools/arith_derive/positional.rs` — the `StartCandidate` variant, the
  x86-shape dispatch, `derive_pointer_components_x86`, and the three unit tests;
  the ARM decoder is the unchanged historical body.
* `src/tools/emit.rs` — the parse-time arithmetic helpers
  (`MADD_VAL_CSEL_MIN`, `MADD_VAL_CSEL_SUB`, `MIN_LE_LEFT`,
  `MADD_VAL_CMOVB_SUB`), the two x86 initialisation pointer arms, and the
  six-arm x86 body split; x86-gated, ARM untouched.

`main` was not touched, nothing was committed or pushed, and no proof script,
`research/axis-a/**`, `TODO.md`, `CLAIMS.md`, the kernel library, or the
exit-carrier code from XCII.435 was edited.

## 13. Resumed run (fresh budget: 2 HOL invocations)

Invocation 1 — `sealed9` on the candidate `a6e09c0e…` (138239 B), no cap fire:

```
===TACTIC EXCEPTION===
Failure("ARITH_RULE `b <= a`: REAL_ARITH `~(&0 <= real_of_int _382016 /\
  &0 <= real_of_int _382017 /\
  real_of_int _382016 + &1 <= real_of_int _382017)`: linear_ineqs: no contradiction")
===RESIDUAL===
1 subgoal (1 total)
```

The residual is the **whole theorem** (`forall p m n z x y a b c pc. … ensures x86 …`),
not a proof residual: the exception is a **construction-time** failure of the
`MIN_LE_LEFT` helper I added in the post-cap fix. Its proof used a bare
`ARITH_TAC` in the `MIN` else branch, where the goal is `b <= a` under
`~(a <= b)`; `ARITH_TAC` does not consume that negated hypothesis, exactly the
failure first seen in the XCII.436 debug script. The wrapper cap line (not a
cap fire; kernel peak 402 MB):

```
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1713892 rc=5 sampled_group_peak_rss_kb=29848 max_process_vmhwm_kb=6220
cap.sh: group=1714312 rc=0 sampled_group_peak_rss_kb=402156 max_process_vmhwm_kb=402156
```

Concrete fix (the run showed the error): the `MIN_LE_LEFT` else branch is
`UNDISCH_TAC `~(a:num <= b)` THEN ARITH_TAC`, as in the ARM `mn_le_succ`.
Regenerated candidate `.bench/xcii436/x86.candidate2.answer`
(`sha256=81008617096d962e4d6482d4265f4498c7ed1c67221940121a7d663fdfc4da3a`,
138291 B). **This fixed candidate was not sealed** (the second granted
invocation was directed at the kernel-library check).

Invocation 2 — kernel-library check:

```
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1719760 rc=0 sampled_group_peak_rss_kb=44260 max_process_vmhwm_kb=6220
```

Resumed-budget ledger: 2 used (`sealed9`, `check_kernel_library.sh`). The
remaining step to the fallback is one sealed run of `x86.candidate2.answer`.

## 14. sealed10 — fallback reached

The fixed candidate `.bench/xcii436/x86.candidate2.answer`
(`sha256=81008617096d962e4d6482d4265f4498c7ed1c67221940121a7d663fdfc4da3a`,
138291 B; identical to the fed copy) was sealed into `.bench/xcii436/sealed10/`
with the same `X86_MK_CORE_EXEC_RULE` command.

```
===RESIDUAL===
1 subgoal (1 total)
```

The single residual is the `NESTED_PASS_STEP` **product-bridge existential
alone** (not a smaller goal):

```
`exists plo hp k1 k2 a13 a14 a15.
     18446744073709551616 = 2 EXP 64 /\
     340282366920938463463374607431768211456 =
     18446744073709551616 * 18446744073709551616 /\
     6277101735386680763835789423207666416102355444464034512896 =
     340282366920938463463374607431768211456 * 18446744073709551616 /\
     a13 +
     18446744073709551616 * a14 +
     340282366920938463463374607431768211456 * a15 =
     18446744073709551616 * h0 + l0 /\
     plo + 18446744073709551616 * hp =
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
     (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) /\
     a13 + plo = val sum_s4 + 18446744073709551616 * k1 /\
     a14 + hp + k1 = val sum_s5 + 18446744073709551616 * k2 /\
     a15 + k2 =
     val sum_s6 +
     18446744073709551616 *
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

The pointer facts are discharged and carried at both states (residual
hypotheses 41/42/45/46 verbatim):

```
 41 [`read R11 s0 =
      word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
 42 [`read R12 s0 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
 45 [`read R12 s1 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
 46 [`read R11 s1 =
      word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
```

Verdict and cap lines:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1725167 rc=5 sampled_group_peak_rss_kb=39824 max_process_vmhwm_kb=6204
cap.sh: group=1725587 rc=0 sampled_group_peak_rss_kb=486284 max_process_vmhwm_kb=486284
```

**Fallback reached.** The exit and both decoded pointer facts (`R11`, `R12`)
are closed at the sealed unit; the product bridge is the only residual; no
`CheckedVerdict` was produced. No cap fired (kernel peak ≈ 475 MB).
