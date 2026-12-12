# XCII.522 — `cmadd` answer path: sequential-phase summation and the exact principal obstruction

Task: T11.77.22 / T11.87.6 / T11.89.22 (residual). Advance the x86
`bignum_cmadd` answer path from "refused before any tactic" toward either a
kernel-checked candidate or a strictly smaller named residual.

**Result in one line:** the answer path now **sums the tail phase's recurrence
over its own decoded bound** (the Rust-level `CMADD_TAIL` summary) and names the
**exact** principal-phase failure (`SummationRefusal::NoTelescopingFront` on the
composed relation) plus the terminal `CMADD_TERMINAL` bridge — instead of the
old opaque "what remains is the kernel instantiation of each phase's recurrence".
The principal recurrence could not be summed: its composed relation is a plain
`mov [z+i],rax` store, so `split_front` finds no loop-carried stored-limb front.
The answer path still **refuses** (no candidate is emitted) and **no kernel
verdict is claimed**. The obstruction is strictly smaller and, in this receipt,
names the exact generated tactic and subgoals.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed).

---

## 1. Reproduction

### 1.1 Memory gate (required before any HOL run)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          53           0           6          59
Swap:            125         105          19
```

59 GiB available ≥ 3 × 12 G. Every HOL run below went through
`tools/cap.sh` with a `12G` cap, one process at a time.

### 1.2 Before (HEAD `87ce635`, binary built from HEAD's `emit.rs`)

```
$ tools/cap.sh 8G -- /tmp/tek-base/debug/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /tmp/cmadd.before.answer
...
ROUTE_REASON reason=sequential-phase index=0 counter=RCX relation=...
ROUTE_REASON reason=sequential-phase index=1 counter=RDI relation=...
ROUTE_REASON reason=sequential-handoff from=0 to=1 bindings=[...]
ROUTE_REASON reason=sequential-assembly order=[0,1] handoffs=1
REFUSED at close: ... What remains is the kernel instantiation of each phase's
recurrence over its own decoded bound and the terminal stored-limb/accumulator
bridge, not the phase assembly itself. The 64x64->128 product is not the blocker.
exit status: 1   (no answer file)
```

There is no `sequential-summary`/`sequential-summed` line (the sequential path
never attempted the summation).

### 1.3 After (this tree, binary rebuilt)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /tmp/cmadd.after.answer
ROUTE_REASON reason=sequential-summary index=1 counter=RDI bound=N1 relation=mem[rsi@0+r10@0*8]@N1 + 2 EXP 64*nsum {k | k < N1} (\k. c1 k) = mem[rsi@0+r10@0*8]@0 + nsum {k | k < N1} (\k. c0 k) + nsum {k | k < N1} (\k. r11 k)
ROUTE_REASON reason=sequential-phase index=0 counter=RCX relation=2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0
ROUTE_REASON reason=sequential-phase index=1 counter=RDI relation=mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0
ROUTE_REASON reason=sequential-assembly order=[0,1] handoffs=1
ROUTE_REASON reason=sequential-summed count=1 phases=[1:RDI:N1]
REFUSED at close: ... the sequential phase (counter RCX) composes per iteration
to `2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 =
2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8]
+ 2 EXP 64*c0` but its symbolic summation refuses: the relation has no
accumulator front with two consecutive versions of opposite coefficient to sum;
the sequential phase (counter RDI) ... sums over its decoded bound to
`mem[rsi@0+r10@0*8]@N1 + 2 EXP 64*nsum {k | k < N1} (\k. c1 k) = ...` ...
The phase recurrence(s) [1:RDI] are summed over their own decoded bounds (the
Rust-level `CMADD_PRINCIPAL`/`CMADD_TAIL` summary); the phase recurrence(s)
[0:RCX] still refuse the summation by name (the exact reason is above), which is
the `CMADD_PRINCIPAL`/`CMADD_TOTAL_FOLD` instantiation gap for those phases, and
the terminal stored-limb/accumulator bridge `CMADD_TERMINAL`
(`nsum_{k<p} B^k*s_k = lowdigits (d + c*a) p` together with
`C_p = highdigits (d + c*a) p`) remains to be instantiated.
exit status: 1   (no answer file)
```

`grep -c 'sequential-summary\|sequential-summed'` is `0` before and `1`/`1`
after. Exit status is `1` in both cases; `/tmp/cmadd.after.answer` is not
created.

---

## 2. What changed

Only `src/tools/emit.rs` (the `VarArith::Madd` answer path) and a regression test.

1. **Sequential phases are summed, not just composed.** The madd route already
   summed the inner recurrence, but only inside `for pair in &plan.nested`. For
   the disjoint `cmadd` phases `plan.nested` is empty, so neither phase was
   summed. The sequential-phase block now:
   * includes the **principal** phase (it is a sequential phase for a
     non-nested shape; previously it was skipped);
   * resolves each phase's bound with
     `LoopBound::from_decoded_in_region(..., phase.head_offset, ...)` — the
     region-scoped resolver, needed because `RDI` is decremented in two places
     across the whole slice (the tail `dec rdi` at stripped `0x66` and the loop
     `dec rdi` at `0x72`), so the whole-slice `from_decoded` refuses
     `NonMonotone` ("updated 2 times");
   * calls `arith_derive::sum_over_bound` and prints
     `ROUTE_REASON reason=sequential-summary ...` on success, or the exact
     `SummationRefusal` on failure;
   * prints `ROUTE_REASON reason=sequential-summed count=... phases=[...]` and
     threads the summed/unsummed phase names into the refusal's `remaining`
     sentence, naming `CMADD_PRINCIPAL`/`CMADD_TOTAL_FOLD` and `CMADD_TERMINAL`.
2. **Regression test** `tests/tools_arith_derive.rs::
   the_live_cmadd_route_sums_the_tail_and_names_the_principal_refusal` runs the
   real `emit_x86` on the `.bench` object/query and asserts the tail summary,
   the exact principal refusal, and that no answer is emitted. It skips cleanly
   without the git-ignored `.bench` inputs.

No `PASS_CLOSE_TACTIC`, no `shape.rs`/`lift.rs`/`compose_body` change, no
routine-name branch. The standard x86/ARM madd answers are untouched (see §5).

---

## 3. The exact residual

### 3.1 Why the principal phase cannot be summed

`sum_over_bound` calls `split_front`, which groups
`Quantity::Value(ValueTerm::Name)` by base name and SSA version and requires
exactly two **consecutive** versions with opposite coefficients; if none is
found it returns `SummationRefusal::NoTelescopingFront` ("the relation has no
accumulator front with two consecutive versions of opposite coefficient to
sum").

The principal composed relation (verbatim above) has name/version groups

| base | versions present | telescoping pair? |
|---|---|---|
| `rax` | `0`, `2` | no — not consecutive |
| `rdx` | `2` | no |
| `c` | `0`, `2`, `3` | no — three versions |
| `r11` | `0` | no |

and the stored limb appears only as the **unversioned** memory term
`qword ptr [rsi+r10*8]` (the `adc [z+i],r11` read) while the stored value is
`rax@2` (the source of `mov [z+i],rax`). Because the principal store is a plain
`mov`, not a read-modify-write `adc [addr],r`, the composed relation has no
`mem@0`/`mem@1` pair for the stored-limb cell, so no front telescopes.

Contrast: the tail phase's body **is** a read-modify-write
(`adc [z+i],r11`), and its composed relation `mem@1 + B*c1 = mem@0 + r11 + c0`
has the consecutive `mem@1`/`mem@0` front, so it sums — this is the new
`sequential-summary index=1` line.

### 3.2 The exact abstract subgoal to instantiate next

To obtain the `CMADD_PRINCIPAL` / `CMADD_TOTAL_FOLD` summary over the decoded
bound `n' = min(p,n)`, the missing machine facts are exactly that lemma's
hypotheses (with `B = 2 EXP 64`, `s_k` the stored limb after pass `k`, `C(k)`
the carried accumulator word and `C(0) = 0`):

```
(!k. k < n' ==> C(k+1) = ((z k + c*x k) + C k) DIV B)
(!k. k < n' ==> s k   = ((z k + c*x k) + C k) MOD B)
```

The decoded relation provides these only after **equating the stored value
`rax@2` with the next stored limb `mem@1` and the loaded `[z+i]` with
`mem@0`**, which requires verifying that the `mov [z+i],rax` store writes the
same typed address (`base rsi`, `index r10`, `stride 8`) that the
`adc [z+i],r11` read-modify-write reads. That address correspondence is the
single next obligation; it is a derivation in the typed lift, not a new
arithmetic lemma (the arithmetic is already kernel-checked: `CMADD_PRINCIPAL`,
`CMADD_TOTAL_FOLD`, `CMADD_TERMINAL`, all `hyps=0`, mask `[1;2;3]`, in
`tools/cmadd_principal_check.ml`, XCII.501).

The terminal bridge is the `CMADD_TERMINAL` conclusion instantiated at the
stated postcondition:

```
nsum {k | k < p} (B^k * s_k) = lowdigits (d + c*a) p
C_p = highdigits (d + c*a) p
```

---

## 4. Kernel run on the generated candidate (the partial skeleton)

The answer path emits no candidate (it refuses at §1.3). The **existing** partial
generator is the only emitted tactic for this target; it was run through the
same kernel harness. Because the committed `research/axis-a/*.csv` have no
`cmadd` row and are not writable under this task, the harness is a byte-for-byte
copy of `tools/sealed_capture.sh` with only `ROOT` and the two CSV paths
redirected to local `.bench/xcii522/` rows (git-ignored; the OCaml unit, kernel,
constructor and adjudicator are the same). The environment was validated first
with `--derive-expected`
(`===EXPECTED=== ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e`).

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii522/partial2.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400
...
===RESIDUAL===
2 subgoals (2 total)
...
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited
  successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2675939 rc=5 sampled_group_peak_rss_kb=39716 max_process_vmhwm_kb=6232
```

The generated tactic (`--mode partial`, 629 bytes, sha256
`976fac1b044145d24189672a6e6573282788ef58468dd9b110360a76172552ca`) is exactly:

```
W64_GEN_TAC `p:num` THEN W64_GEN_TAC `z:num` THEN X_GEN_TAC `d:num` THEN
W64_GEN_TAC `c:num` THEN W64_GEN_TAC `n:num` THEN W64_GEN_TAC `x:num` THEN
X_GEN_TAC `a:num` THEN X_GEN_TAC `pc:num` THEN
REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_CMADD_EXEC] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN PRINT_GOAL_TAC THEN
ASM_CASES_TAC `p:num = 0` THENL [ ALL_TAC;
  ENSURES_WHILE_UP_TAC `p:num` `pc + 0x2d` `pc + 0x4e`
    `\k s. read RCX s = word k /\ read RDI s = word p /\ read RSI s = z /\
           read RSI s = z /\ read R8 s = x`
  THEN PRINT_GOAL_TAC THEN ASM_REWRITE_TAC[] ]
```

The two remaining subgoals are:

1. `~(p = 0)` ⇒ the `ENSURES_WHILE_UP_TAC` bundle (the four `ensures` premises:
   initial `pc+1 -> pc+0x2d`, body `forall i`, back edge, exit). This skeleton's
   invariant is the frame-only one above; its `UP` direction and `p` count do
   **not** match the decoded `DOWN` loop of `min(p,n)` limbs, so this is a
   skeleton, not a sound partial proof. That is a further reason the **answer**
   path refuses rather than emitting it.
2. `p = 0` ⇒ the full zero-trip `ensures` goal (the decoded early return).

No `===CLOSED===`, no `===VERDICT===`, no `status=checked` was printed. **No
verdict is claimed. No full `cmadd` answer was emitted.**

---

## 5. Non-regression controls

Standard x86 madd answer (must stay byte-identical):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.after.answer
$ sha256sum /tmp/madd.after.answer ; wc -c /tmp/madd.after.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.after.answer
169177 /tmp/madd.after.answer
```

150 mutation variants: a baseline binary was built from **HEAD's** `emit.rs`
(`CARGO_TARGET_DIR=/tmp/tek-base`, so the only difference is this change), and
all 150 (`register_permutation`, `schedule_reordering`,
`instruction_substitution`) were emitted with both binaries and compared:

```
$ tools/cap.sh 1800 8G -- python3 .bench/xcii522/sweep150.py <emit_x86> <out.json>
variants: 150 DIFFS: 0
all rc==0: True
```

The specified sweep (`.bench/xcii503/sweep.py`, 100 variants) also matches:
`DIFFS: 0`.

Tests and lints (all capped at `8G`, sequential):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 914 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 172 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  (includes the new the_live_cmadd_route_sums_the_tail_and_names_the_principal_refusal)

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile ... (clean)
```

---

## 6. Honest boundary

* **Established:** the tail phase's recurrence is summed over its decoded bound
  from the typed lift (`sequential-summary index=1`), the two-phase assembly and
  handoff are reported, and the principal failure is named with the exact
  `SummationRefusal` (`NoTelescopingFront`) and the exact abstract hypotheses
  (`CMADD_PRINCIPAL`) that remain. This is strictly smaller than the XCII.457
  residual ("the kernel instantiation of each phase's recurrence").
* **Not established:** the principal recurrence is **not** summed, because the
  composed relation has no loop-carried stored-limb front (plain `mov` store vs.
  read-modify-write). No answer is emitted, no HOL proof runs to closure, and no
  kernel verdict is claimed. The next concrete obligation is the verified
  `mov [z+i],rax` ⇔ `adc [z+i],r11` address correspondence that would rename
  `rax@2 -> mem@1` and `[z+i] -> mem@0` and let `split_front` telescope.
* **No faked verdict:** the only kernel transcript is the partial skeleton's,
  which leaves two subgoals and is rejected by the adjudicator
  (`MissingVerdict`). No `===VERDICT===`, no `===CLOSED===`.

---

## 7. Files and git state

Changed (allowed):

```
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

Not touched: `TODO.md`, `README*`, `CHANGELOG*`, `Cargo.toml`, `Cargo.lock`,
`src/tools/arith_derive/pass_close.rs`, `research/axis-a/**`, `.bench/ml_files/**`,
`proofs/**`, `.bench/s2n-bignum/**/proofs/**`, any frozen/evidence table. All
HOL runs were `12G`-capped, `-j1`, one process at a time. No branch switch, no
commit, no push.
