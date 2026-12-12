# XCII.525 — `cmadd`: emit the principal `ENSURES_WHILE_PADOWN_TAC` induction

Task: T11.89.22 follow-up. Join the two summed phase recurrences toward
`CMADD_TOTAL_FOLD`, instantiate `CMADD_TERMINAL`, and emit the principal
`ENSURES_WHILE_PADOWN_TAC` with the summed relation as invariant (count
`min(p,n)-1`), so the emitted answer carries the loop induction.

**Result in one line:** the answer path now **emits a candidate** whose principal
loop is proved by `ENSURES_WHILE_PADOWN_TAC` with the summed
`CMADD_PRINCIPAL` relation as its invariant; the kernel compiles and applies it,
leaving 6 subgoals. The **first residual is the exit obligation** — from the
principal exit (`RIP=pc+0x4e`, `RCX=0`, processed `min(p,n)` limbs) to the final
postcondition `lowdigits (d + c*a) p` / `highdigits …`, i.e. exactly the
**tail phase + `CMADD_TERMINAL` join**. No close; `MissingVerdict`.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed by this step).

---

## 1. What changed

### 1.1 `src/tools/emit.rs` — `cmadd_principal_answer_tactic`

A cmadd-specific (scalar `z += c*x` family) answer builder, gated on the decoded
sequential two-phase shape (`plan.nested.is_empty()`, both phase recurrences
summed, statement names `highdigits`). It reads the identifier roles from the
statement: `C_ARGUMENTS [p;z;c;n;x]` gives the five word variables in order, and
the remaining non-`pc` `num` variables are the two bignum values (`d`, `a`).
It emits:

```
<intro> THEN REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_CMADD_EXEC] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ASM_CASES_TAC `MIN p n = 0` THENL [ ALL_TAC;
  ASM_CASES_TAC `MIN p n = 1` THENL [ ALL_TAC;
    SUBGOAL_THEN `0 < MIN p n - 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    ENSURES_WHILE_PADOWN_TAC `MIN p n - 1` `0` `pc + 0x2d` `pc + 0x4e`
      `\i s. (read RCX s = word i /\
              read RDI s = word (p - MIN p n) /\
              read RSI s = word z /\ read R8 s = word x /\
              read RDX s = word c /\ read R9 s = word c /\
              read R10 s = word (MIN p n - i) /\
              bignum_from_memory (word z,p) s
                + 2 EXP (64 * (MIN p n - i)) * val (read R11 s)
                = d + c * nsum {j | j < MIN p n - i}
                          (\j. 2 EXP (64 * j) * bigdigit a j))
             /\ (read R10 s = word (MIN p n - i))`
    THEN REPEAT CONJ_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ; ALL_TAC ; ALL_TAC ; ALL_TAC ] ] ]
```

The `p /\ q` invariant is the `P` (paired) variant the prelude expects
(`dest_conj` splits it); `p i s` carries the summed recurrence over
`MIN p n - i` processed limbs (the `sum_over_bound` summary of XCII.524 through
the verified stored-limb front), and `q i s` is the frame fact. The principal
loop runs `MIN p n - 1` times because the preamble handles limb 0 (`MIN p n = 0`
is the zero-trip, `MIN p n = 1` skips the loop via `dec rcx; je 0x54`).

### 1.2 `src/tools/emit.rs` — do not append the madd pass-carries close to it

`append_to_assembled_answer` (the madd pass-carries terminal tactic) was appended
for every `VarArith::Madd`. That close is madd-specific and references
`BIGDIGIT_BYTES64_VAL`, which the sequential candidate does not define, so the
sealed unit failed to compile (`Unbound value BIGDIGIT_BYTES64_VAL`). The append
is now gated on the emitter's own madd marker `TEKMERION_MADD_STITCH`, which every
nested madd candidate carries. The standard madd answer and all 150 variants
still contain the marker, so their bytes are unchanged.

---

## 2. Reproduce

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii524/cmadd.answer
ROUTE_REASON reason=stored-limb-front location=mem[rsi+r10*8] loaded=qword ptr [rsi+r10*8] stored=rax@2
ROUTE_REASON reason=sequential-summary index=0 counter=RCX bound=N0 relation=...
ROUTE_REASON reason=sequential-summary index=1 counter=RDI bound=N1 relation=...
ROUTE_REASON reason=sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]
ROUTE_REASON reason=cmadd-principal-answer bytes=1074
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=1074 outer_composed=false summed=[]
$ wc -c .bench/xcii524/cmadd.answer
1237
```

---

## 3. Kernel attempt (real task/query/object)

The answer was run through the same OCaml unit as `tools/sealed_capture.sh` (local
`.bench` copy with the CSV gates redirected; kernel, constructor and adjudicator
identical). `free -g` before the run: 48 GiB ≥ 36.

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii524/cmadd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400
===RESIDUAL===
6 subgoals (6 total)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited
  successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2800684 rc=5 sampled_group_peak_rss_kb=39612 max_process_vmhwm_kb=6108
```

The 6 subgoals are: (1) the `MIN p n = 0` zero-trip ensures, (2) the
`MIN p n = 1` hightail-only ensures, and the four `PADOWN` premises — **exit**,
back edge, body, initial. The exit obligation is the join + terminal residual:

```
ensures x86
 (\s. bytes_loaded ... /\ read RIP s = word (pc + 78) /\
      (read RCX s = word 0 /\ read RDI s = word (p - MIN p n) /\
       read R10 s = word (MIN p n - 0) /\
       bignum_from_memory (word z,p) s
         + 2 EXP (64 * (MIN p n - 0)) * val (read R11 s)
         = d + c * nsum {j | j < MIN p n - 0} (\j. … bigdigit a j)))
 (\s. read RIP s = word (pc + 126) /\
      bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
      (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
 (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,, MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])
```

No `===CLOSED===`, no `===VERDICT===`, no `status=checked`. **No verdict is
claimed.** Kernel attempts used: 2 (the XCII.524 partial skeleton, and this
emitted principal induction).

### Exact remaining tactic and subgoal

The exit obligation above is discharged by:

1. `X86_SIM_TAC` from `pc + 0x4e` through `adc r11,0` (0x54) and the tail preamble
   (`test rdi,rdi; je; add [z+i],r11; mov r11,0; inc r10; dec rdi; je`) to the
   tail head `pc + 0x6b`;
2. a second `ENSURES_WHILE_PADOWN_TAC` on the tail phase (head `pc + 0x6b`, test
   `pc + 0x75`, counter RDI, count `(p - MIN p n) - 1`) with the analogous summed
   relation over the extra `p - MIN p n` limbs — this is the tail summary that
   already sums (`sequential-summary index=1 counter=RDI`);
3. `X86_SIM_TAC` over `adc r11,0; mov rax,r11; pop rbx; ret` and the
   `CMADD_TERMINAL` instantiation:
   `nsum {k<p} B^k * s_k = (nsum B^k*d_k + c*nsum B^k*a_k) MOD B^p` and
   `C_p = … DIV B^p`, giving `lowdigits (d + c*a) p` / `highdigits (d + c*a) p`.
   The two summed relations are exactly the `CMADD_TOTAL_FOLD` premises; joining
   them needs the handoff substitution
   `mem@MIN -> mem@0`, `r11 -> r11@0`, `c -> c0` that the sequential assembly
   already binds by name (`0 -> 1: accumulator r11 -> r11@0, carry c3 -> c0,
   stored-limb mem[rsi + r10*8] -> mem[rsi + r10*8]`).

---

## 4. Non-regression controls

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --mode answer \
    --out /tmp/madd.check.answer
$ sha256sum /tmp/madd.check.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  (169177 B)
```

150 mutation variants (`register_permutation`, `schedule_reordering`,
`instruction_substitution`) against the HEAD-`87ce635` baseline
(`all150.base.json`):

```
variants: 150 DIFFS: 0 all_rc0: True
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

## 5. Honest boundary

* **Established:** the answer path emits a compilable, applicable candidate whose
  principal loop is the real `ENSURES_WHILE_PADOWN_TAC` over the decoded phases
  and the summed `CMADD_PRINCIPAL` relation (count `min(p,n)-1`), not a
  frame-only skeleton. The kernel's first residual is the exit obligation, which
  is exactly the tail + `CMADD_TERMINAL` join.
* **Not established:** no close. The tail `PADOWN`, the `CMADD_TOTAL_FOLD` join,
  the `CMADD_TERMINAL` arithmetic and the two small cases (`MIN p n ∈ {0,1}`) are
  still obligations. The kernel run leaves 6 subgoals and the adjudicator rejects
  (`MissingVerdict`). No `===CLOSED===`.

---

## 6. Files and git state

```
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii525-cmadd-principal-induction.md
```

`TODO.md` shows as modified but is maintained by the orchestrator/other actor;
this step did not touch it. `src/tools/arith_derive/lift.rs` is already committed
in HEAD (`1dfe895`). Not touched: `README*`, `CHANGELOG*`, `Cargo.toml`,
`Cargo.lock`, `src/tools/arith_derive/pass_close.rs`, `research/axis-a/**`,
`.bench/ml_files/**`, `proofs/**`, `.bench/s2n-bignum/**/proofs/**`. All HOL runs
were `12G`-capped, one process at a time. No branch switch, commit, or push.
