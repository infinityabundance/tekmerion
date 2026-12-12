# XCII.524 — `cmadd`: verified stored-limb front and the principal-phase summation

Task: T11.89.22 follow-up. Add the verified stored-limb address correspondence
for the principal phase, so `mov [z+i],rax` and `adc r,[z+i]` are recognised as
the same cell; relabel `rax@2 -> mem@1` and `[z+i] -> mem@0`; and let
`split_front`/`sum_over_bound` accept the principal recurrence.

**Result in one line:** the correspondence is verified and the principal
recurrence now **sums over its decoded bound** (previously it refused
`NoTelescopingFront`). Both phases of `cmadd` are now summed at the Rust/
certificate level (`sequential-summary index=0 counter=RCX` and `index=1
counter=RDI`, `sequential-summed count=2`). The answer path still **refuses**;
a kernel run on the emitted partial skeleton leaves 2 subgoals and the
adjudicator returns `MissingVerdict`. The remaining obstruction is now the
**join of the two summed recurrences into `CMADD_TOTAL_FOLD` plus the
`CMADD_TERMINAL` bridge**, not the principal summation.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed).

---

## 1. Reproduction (before §2, after §2)

Before this step (XCII.522 state) the tail summed but the principal refused:

```
the sequential phase (counter RCX) composes per iteration to `...` but its
symbolic summation refuses: the relation has no accumulator front with two
consecutive versions of opposite coefficient to sum
```

After this step:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /tmp/cmadd.final.answer
ROUTE_REASON reason=stored-limb-front location=mem[rsi+r10*8] loaded=qword ptr [rsi+r10*8] stored=rax@2
ROUTE_REASON reason=sequential-summary index=0 counter=RCX bound=N0 relation=2 EXP 64*mem[rsi+r10*8]@N0 + 2 EXP 64^3*nsum {k | k < N0} (\k. c2 k) + 2 EXP 64^2*nsum {k | k < N0} (\k. c3 k) + 2 EXP 64^2*nsum {k | k < N0} (\k. rdx k) = 2 EXP 64*mem[rsi+r10*8]@0 + 2 EXP 64*nsum {k | k < N0} (\k. (rax k * r9 k)) + 2 EXP 64*nsum {k | k < N0} (\k. c0 k) + 2 EXP 64*nsum {k | k < N0} (\k. r11 k)
ROUTE_REASON reason=sequential-summary index=1 counter=RDI bound=N1 relation=mem[rsi@0+r10@0*8]@N1 + 2 EXP 64*nsum {k | k < N1} (\k. c1 k) = mem[rsi@0+r10@0*8]@0 + nsum {k | k < N1} (\k. c0 k) + nsum {k | k < N1} (\k. r11 k)
ROUTE_REASON reason=sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]
... REFUSED at close: ... Every phase recurrence [0:RCX, 1:RDI] is summed over
its own decoded bound (the Rust-level `CMADD_PRINCIPAL`/`CMADD_TAIL` summary; the
principal one through the verified stored-limb front `mem[...]@0/@1`, so
`mov [z+i],rax` and `adc r,[z+i]` are the same decoded cell). What remains is to
compose the two summed recurrences into the joined `CMADD_TOTAL_FOLD` relation
(chaining the principal's terminal stored limb and accumulator/carry into the
tail entry) and to instantiate the terminal stored-limb/accumulator bridge
`CMADD_TERMINAL` ... The 64x64->128 product is not the blocker.
exit status: 1   (no answer file)
```

---

## 2. What changed

### 2.1 `src/tools/arith_derive/lift.rs` — `expose_stored_limb_front`

A new public function verifies, from the decoded `Step`s and the composed
`LinearEquation`, that a plain store `mov [addr], r` and an earlier memory-source
carry add `adc/adcx/add/sbb/sbc/sub r', [addr]` name the **same** decoded cell:

* both operands parse with the existing `stored_limb_address` grammar
  (`base + index*stride`, `qword`, stride 8, displacement 0);
* the two `StoredLimbAddress` values are equal;
* neither address register is written between the read and the write
  (`writes_first_operand` over the intervening steps → `AddressMoved`);
* the load destination is a general register (a memory destination is the
  existing read-modify-write channel, not this correspondence);
* the store source is a general register distinct from the address registers.

It then relabels exactly the two relation quantities it found — the loaded word
(the raw `qword ptr [...]` operand, which `source_symbol` keeps as a value name)
and the stored value (the highest SSA version of the store's source register) —
to `mem[base+index*stride]@0` and `mem[...]@1`, and refuses `NotOpposite` unless
their coefficients are exact negatives in `Z[B]`. The returned relation has the
consecutive-version front `split_front` requires. Nothing is keyed to a
register, routine, task id or step index.

New public types: `StoredLimbFront { location, loaded, stored, relation }` and
`StoredLimbFrontRefusal { NoStore, NoMatchingLoad, AddressMoved,
StoreSourceNotRegister, LoadAbsent, StoredAbsent, NotOpposite }`, both exported
through the module's existing `pub use lift::*`.

### 2.2 `src/tools/emit.rs` — wire it into the sequential summation

In the sequential-phase summation loop, before `sum_over_bound`, the emitter now
calls `expose_stored_limb_front(slice, arch_kind, &composed.relation)`. On success
it prints `ROUTE_REASON reason=stored-limb-front ...` and sums the relabelled
relation; otherwise it keeps the composed relation (a read-modify-write phase
already carries its typed front). The residual sentence is now conditional: when
every non-nested phase sums, it names the remaining join into `CMADD_TOTAL_FOLD`
and the `CMADD_TERMINAL` bridge instead of a phantom summation refusal.

### 2.3 Tests — `tests/tools_arith_derive.rs`

* `the_stored_limb_store_and_load_expose_a_verified_front` — the principal
  fixture exposes `mem[rsi+r10*8]`, `loaded=[rsi+r10*8]`, `stored=rax@*`, the
  `@0`/`@1` coefficients cancel, and a store to a **different** index is refused
  `NoMatchingLoad`.
* `the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front`
  — the real `emit_x86` on the `.bench` object/query prints the
  `stored-limb-front` line, both `sequential-summary` lines,
  `sequential-summed count=2`, the summed principal `rax*k * r9*k`, names
  `CMADD_TOTAL_FOLD`/`CMADD_TERMINAL`, and still refuses without writing a file.

---

## 3. The exact summed relation (principal)

The relabelled per-iteration relation is the existing principal composition with
`[z+i] -> mem@0` and `rax@2 -> mem@1`, summed over the decoded RCX bound `N0`:

```
2^64*mem[rsi+r10*8]@N0
  + 2^192*nsum_{k<N0} c2(k) + 2^128*nsum_{k<N0} c3(k)
  + 2^128*nsum_{k<N0} rdx(k)
= 2^64*mem[rsi+r10*8]@0
  + 2^64*nsum_{k<N0} (rax(k) * r9(k))
  + 2^64*nsum_{k<N0} c0(k) + 2^64*nsum_{k<N0} r11(k)
```

`sum_over_bound` builds the `Summation` and `certificate.check()` replays (front
telescopes, interior cancels); the outstanding bound/termination obligations are
the standard `LoopDomainCertificate` ones, not new arithmetic. This is the
Rust-level `CMADD_PRINCIPAL`/`CMADD_TOTAL_FOLD` summary over the decoded bound.

---

## 4. Kernel attempt (the real task/query/object)

The answer path refuses, so the emitted artifact is the existing partial skeleton
(629 bytes, sha256
`976fac1b044145d24189672a6e6573282788ef58468dd9b110360a76172552ca`, regenerated
from the current build). It was run through the same OCaml unit as
`tools/sealed_capture.sh` (a local `.bench` copy with the CSV gates redirected,
since the committed CSVs have no `cmadd` row; the kernel, constructor and
adjudicator are the same). `free -g` before the run: 48 GiB available ≥ 36.

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii524/partial.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400
===RESIDUAL===
2 subgoals (2 total)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited
  successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2756191 rc=5 sampled_group_peak_rss_kb=39948 max_process_vmhwm_kb=12912
```

The two subgoals are (1) the `~(p = 0)` `ENSURES_WHILE_UP_TAC` bundle (initial,
body, back, exit) and (2) the `p = 0` zero-trip ensures. No `===CLOSED===`, no
`===VERDICT===`, no `status=checked`. **No verdict is claimed.**

The exact next tactic is a decoded `ENSURES_WHILE_PDOWN_TAC` over the principal
phase (`pc + 0x2d`/`pc + 0x4e`, counter RCX) with the summed relation above as
its invariant and the decoded count (`min(p,n)-1`), followed by the tail phase
and the terminal bridge; its four `ensures` obligations are the machine loop
induction, and the two summed recurrences still have to be joined into
`CMADD_TOTAL_FOLD` (principal terminal `mem@N0`/`r11`/`c3` into the tail entry
`mem@0`/`r11@0`/`c0`) before `CMADD_TERMINAL` applies.

---

## 5. Non-regression controls

Standard x86 madd answer (byte-identical):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.final.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.final.answer
169177 bytes
```

150 mutation variants: a baseline binary was built from **HEAD's** `emit.rs` and
`lift.rs` (`CARGO_TARGET_DIR=/tmp/tek-base2`), and all 150
(`register_permutation`, `schedule_reordering`, `instruction_substitution`) were
emitted with both binaries and compared:

```
variants: 150 DIFFS: 0
```

Tests and lints (all `8G`-capped, sequential):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 914 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 173 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile ... (clean)
```

---

## 6. Honest boundary

* **Established:** the principal store/load pair is verified as one decoded cell
  and relabelled, so the principal recurrence now sums over its decoded bound;
  both `cmadd` phases are summed at the Rust/certificate level. This is strictly
  stronger than XCII.522 (principal refused) and removes the last summation
  refusal.
* **Not established:** no answer is emitted and no HOL proof runs to closure. The
  remaining arithmetic step is the join of the two sums into `CMADD_TOTAL_FOLD`
  plus `CMADD_TERMINAL`; the remaining machine step is the loop induction (the
  `ENSURES_WHILE_*` obligations). The kernel run on the emitted skeleton leaves
  two subgoals and is rejected (`MissingVerdict`); no `===CLOSED===`.
* **No faked verdict.** The only kernel transcript is the partial skeleton's.

---

## 7. Files and git state

```
 M src/tools/arith_derive/lift.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii524-cmadd-stored-limb-front.md
```

`TODO.md` shows as modified in `git status` but was changed by a **different**
actor during this session (the added text references XCII.523 evidence refresh);
this step did not touch it. Not touched by this step: `README*`, `CHANGELOG*`,
`Cargo.toml`, `Cargo.lock`, `src/tools/arith_derive/pass_close.rs`,
`research/axis-a/**`, `.bench/ml_files/**`, `proofs/**`,
`.bench/s2n-bignum/**/proofs/**`. All HOL runs were `12G`-capped, one process at
a time. No branch switch, no commit, no push.
