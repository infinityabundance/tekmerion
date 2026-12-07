# XCII.324 — the x86 `madd` rotation/role gap is closed, but the answer assembly is ARM-tactic-specific

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `774c141`).
- **Task:** T11.53.2 — close x86 `bignum_madd` through the shared store-conservation
  machinery (the first cross-ISA transfer).
- **Result in one line:** both named blockers are **resolved** — the inner relation
  now drops the literal-zero source and the explicitly-named top carry out, and the
  three accumulator word roles `r13`/`r14`/`r15` are decoded from the `add`/`adc`
  triple (the propagated carry is identified as `V_k = B*r14 + r13`, `r14` promoted
  from `r15`). The emitter then produces a 69,070-byte candidate, but the candidate
  is an **ARM** proof skeleton: the official evaluator's syntactic gate rejects it
  with `Error: Unbound value ARM_SIM_TAC`. **Deliverable B.** The default route
  refuses by name at the ARM-only answer assembly; no answer file is written,
  coverage stays **255/898**, and every golden is byte-identical.

---

## 1. What was fixed (both named blockers)

### 1a. The inner relation's spurious contributions

The inner body composes to

```
2 EXP 64^2*r15@1 + r13@1 + 2 EXP 64*r14@1 + 2 EXP 64^3*c4
  = rax@0*qword ptr [r12] + r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + 2 EXP 64^2*0x0
```

Two terms are not contributions:

- `2 EXP 64^2*0x0` — the literal zero source of `adc r15, 0x0`. A literal zero
  adds nothing to the digit sum, exactly like the ARM `adc x8, xzr, xzr`.
- `2 EXP 64^3*c4` — the carry out of the x86 top `adc`, which writes the carry
  flag (ARM's top `adc` does not). It is the window's **overflow channel**, not a
  second contribution.

`is_zero_operand` (`src/tools/arith_derive/lift.rs`) now recognises a literal zero
immediate (`0`, `0x0`, `$0`, …) in addition to `xzr`/`wzr`, so the `0x0` term never
enters the typed relation.

`AccumulatorWindow::from_recurrence` (`src/tools/arith_derive/defect.rs`) now moves
exactly one positive **carry** term at weight `B^(top+1)` out of `others` and treats
it as the window's declared overflow; the window is then validated against the input
minus that one term. `derive_overflow_correction` sums the window's naive relation
(the declared overflow is supplied by the operator, not already present in the
summed step). The "exactly one negative contribution" check is **not relaxed**: after
removing the declared overflow there must still be exactly one `-1` contribution and
no other positives (pinned by `the_declared_x86_overflow_carry_is_absorbed_by_the_window`).

The defect operator now reports success on the live route:

```
the defect operator finds the missing overflow: defect `(-2 EXP 64^3)*nsum {k | k < N} (\k. q k)`,
chosen correction overflow with exact coefficient -2 EXP 64^3,
corrected invariant `r13@N + 2 EXP 64*r14@N + 2 EXP 64^2*r15@N + 2 EXP 64^3*nsum {k | k < N} (\k. q k)
  = r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + nsum {k | k < N} (\k. (rax k * qword ptr [r12] k))`,
range obligation `r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + rax@0*qword ptr [r12] < 2 EXP 64^3`
(stated, not proved)
```

### 1b. The three ordered accumulator word roles

`carried_state` (`src/tools/arith_derive/eliminate.rs`) recognised accumulator words
only by the ARM carry-threading mnemonics (`adds`/`adcs`/`adc`/`adcx`/`adox`). The
x86 chain's **low** word is a plain `add` (`add r13, rax`), so only `r14`/`r15` were
seen. A new decoder, `is_x86_carry_chain_low_word`, recognises the adc-triple shape:
an `add` to a register immediately consumed by an `adc` into a different register.
No register spelling is involved.

The x86 zeroing idiom `xor r15, r15` is now a **pure write** for the carried scan
(it writes a constant zero without depending on the old value), so the zeroed top
word is not counted as carried — matching the ARM `x8` top.

The decoded contract is now exactly the chain and its carried pair:

```
accumulator channels [r13, r14, r15], carried [r13, r14, r10, rsi]
the propagated carry is `V_k = 2 EXP 64*r14 + r13` (`r14` promoted from `r15`)
```

The three words are registered as `RegisterRole::Word` from this decoded chain, so
`accumulator_word_order` returns `["r13","r14","r15"]` (not a default to `X6/X7/X8`).
The new test `the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present`
pins it against the live object.

## 2. The live x86 route after the fixes

```console
$ tools/cap.sh 12G -- target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x324final2.tactic
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15
ROUTE_REASON reason=pointer-derivation-refused inner_counter=RBX detail=the inner operand pointers cannot be derived from the decoded addresses: expected two operand loads in the inner body, decoded 0
REFUSED at close: … accumulator channels [r13, r14, r15], carried [r13, r14, r10, rsi]; the propagated carry is `V_k = 2 EXP 64*r14 + r13` (`r14` promoted from `r15`); … the answer assembly refuses: the madd answer assembly is ARM-tactic-specific (`ARM_SIM_TAC`, `ARM_VACCSTEP_KEEP_TAC`, the ARM state/flag conventions); the x86 template binds `X86_SIM_TAC`/`X86_ACCSTEPS_TAC`, so the candidate fails its syntactic gate with `Unbound value ARM_SIM_TAC`. The x86 close needs the x86 simulation backend for the composed skeleton
rc=1, no output file
```

- The two old clauses are gone: `grep -c "exactly one negative contribution"` = **0**,
  `grep -c "needs three word roles"` = **0** (on the run).
- The default route **refuses** (`rc=1`, no answer file). The new named refusal is the
  ARM-only answer assembly.
- `pointer-derivation-refused` is unchanged and is **not** the blocker: the outer
  relation is derived by the `eliminate.rs` path; the pointer components only enrich
  the inner invariant (which currently spells `(rax k * qword ptr [r12] k)`). Teaching
  `derive_pointer_components` the x86 indexed/`mulq` shapes is a separate derivation
  improvement, not what makes the candidate type-check.

## 3. Why this is Deliverable B: the emitted candidate cannot type-check

With the refusal temporarily bypassed (`TEKMERION_ALLOW_X86_MADD_CANDIDATE=1`, not
committed), the route emits a **69,070-byte** candidate:

| artefact | bytes | sha256 |
| --- | ---: | --- |
| `/tmp/x324final.tactic` | **69,070** | `85d5b434e108c298535ff51a99382fcd03a11f0976c745a738584c51c08dc869` |

(Re-emitting after the defect-operator overflow fix produces the same bytes: that fix
changes the refusal text, not the assembled skeleton.)

The official evaluator's syntactic gate rejects it:

```console
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii324-judge-final 1)
x86.bignum_madd.BIGNUM_MADD_CORRECT: syntactic check FAILED
eval-20261207_200039
```

The exact compiler error, reproduced without the script's stderr suppression:

```console
$ ocamlc -pp "…/hol.sh -pp" -I …/hol-light -i x86.bignum_madd.BIGNUM_MADD_CORRECT.manual.synchk.ml
Error: Unbound value ARM_SIM_TAC
Hint:   Did you mean ASM_SIMP_TAC?
```

The candidate is the ARM `madd` skeleton: `ASSEMBLE_MADD` renders `ARM_SIM_TAC`,
`ARM_ACCSIM_TAC`, `ARM_VACCSTEP_KEEP_TAC`, `ARM_VSTEPS_TAC`
and the ARM state/flag conventions for **both** architectures. The x86 template binds
`X86_SIM_TAC`/`X86_ACCSTEPS_TAC` and has no `ARM_SIM_TAC`. A one-token swap is not
enough: the invariant also hardcodes the ARM bound registers `X0`/`X2`/`X4` in the
role map (`emit.rs`), and the non-discarding `*_VACCSTEP_KEEP_TAC` stepper is ARM-only.
A correct x86 proof needs an x86 rendering of the composed skeleton — a structural
change, not a decoded role.

## 4. What was ruled out

- **Not a relation term / coefficient.** The relation is now correct: the `0x0`
  literal is dropped, the `c4` top carry is the recognized overflow, and the defect
  operator finds exactly the `-B^3*q` overflow.
- **Not a missing role.** The three word roles are decoded from the chain; the
  propagated carry is identified; `accumulator_word_order` returns all three.
- **Not the pointer derivation.** The outer composition succeeds with the pointer
  components absent; the refusal is at the tactic backend.
- **Not a weakened check.** The "exactly one negative contribution" rule and the
  three-word requirement are intact; the refusal is added *in front of* emission.
- No sealed target was probed. Only the exposed
  `.bench/s2n-bignum/x86/generic/bignum_madd.o` and the x86 statement/setup template
  were read; the upstream proof body was **not** used as an answer.

## 5. Provenance

The x86 inner relation, the three word roles, the carried pair and the propagated
carry are **derived** from the decoded instruction stream (the `add`/`adc` triple, the
zeroing idiom, the epilogue rotation). The upstream ARM `W*C` formulation was not
copied into the x86 derivation, and no upstream x86 proof text was reused. The
emitted candidate is the existing shared assembly, which is ARM-shaped; that is the
blocker recorded here, not a claimed cross-ISA construction.

## 6. Validation

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile … rc=0

$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --no-fail-fast
RC=0
test result: ok blocks = 183
test result: FAILED blocks = 0
1750 tests passed (including the 131 tools_arith_derive tests and 30 eliminate::tests)

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … rc=0
```

New/changed tests:

- `tests/tools_arith_derive.rs`
  - `the_declared_x86_overflow_carry_is_absorbed_by_the_window` — absorbs `B^3*c4`,
    reconstructs the exact relation, and still refuses a non-carry positive.
  - `a_literal_zero_source_is_dropped_from_the_x86_accumulator_relation` — a composed
    x86 `mul`/`add`/`adc`/`adc 0x0` body contains no `0x0` contribution.
- `src/tools/arith_derive/eliminate.rs`
  - `the_x86_zeroing_idiom_is_a_pure_write_for_the_carried_scan` (supersedes the
    XCII.307 read classification; the top word is correctly excluded).
  - `the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present`
    (supersedes `the_x86_madd_carries_both_accumulator_words…`).

### Goldens — byte-identical

```console
29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  arm.bignum_add
123653 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  arm.bignum_madd
25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  x86.bignum_add
5760   9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  x86.bignum_muladd10
```

### Coverage

`research/axis-a/coverage-summary.json`: `total = 898`, `official_accepted = 255`.
Unchanged; no ledger row, replay extension, or evidence-dimension row is added.

### Sealed freeze

No release artifact was rebuilt (`target/release/{emit,emit_x86}` untouched), so
`tests/xcii228_sealed_freeze.rs` passes (inside the 183 ok blocks). No re-freeze was
performed: the trusted base does not grow on a refusal.

## 7. Next concrete step

Implement the x86 simulation backend for the composed `madd` skeleton:

1. Render the inner/outer obligations with `X86_SIM_TAC`, `X86_ACCSTEPS_TAC` (and an
   x86 non-discarding stepper equivalent to `ARM_VACCSTEP_KEEP_TAC`) instead of the
   ARM tactic names; the x86 template has no `ARM_SIM_TAC`.
2. Decode the bound registers from the ABI/roles rather than the hardcoded ARM
   `X0`/`X2`/`X4` (`emit.rs` role map) — the SysV arguments are `rdi`/`rdx`/`r8` for
   `p`/`m`/`n`.
3. Re-emit, run the syntactic gate, then the official judge (combine → run → collect),
   and only then claim an accepted row. The dependency-closed replay extension belongs
   to that step, not this one.

A separate, non-blocking improvement: teach `derive_pointer_components`
(`src/tools/arith_derive/positional.rs`) the x86 `mov reg, qword ptr [base+index*8]`
and `mul qword ptr [base]` address shapes so the inner invariant names the operand
arrays instead of raw `rax`/`qword ptr [r12]`.

## 8. Scope

**Resolved:** the literal-zero relation term, the declared x86 overflow carry, the
three accumulator word roles, the zeroing-idiom carried scan, and the propagated
carry `V_k = B*r14 + r13`.

**Not claimed:** an x86 `madd` answer, a judge `OK`, or coverage 256. The default
route refuses; coverage is **255/898**; every golden is byte-identical.

## 9. Resource record

`free -g` before the runs: total `125`, used `87`, free `10`–`12`, available
`37`–`38` G — above the required 36 GB and 3× the 12 G cap. Every build/test/run
went through `tools/cap.sh 12G`; the evaluator runs used
`../tools/cap.sh 12G -- python3 combine-answer-and-setup.py …` per XCII.300. No HOL
proof build was run; `.bench/` artefacts are not committed.
