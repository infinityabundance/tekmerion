# XCII.425 — literal-word normalisation and the pointer-successor identity

**Status.** **Partial, fail-closed.** The general literal-word pass and the
pointer-successor fact are implemented and emitted, and both are checked by the
kernel (`hyps=0`, mask `[1,2,3]`). The x86 emitted candidate still fails closed
with **four residuals**, so no `CheckedVerdict` exists and the construction
record is unchanged (`emitter_reproduces: false`, `hand_choices.count: 18`).

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33           4           0          87          92
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. The sealed run was capped at
`12G`; the build and the tests at `8G`; no cap fired. The sealed launch peak was
`sampled_group_peak_rss_kb=307660 max_process_vmhwm_kb=307660`.

## 2. The literal-word pass (`arith_derive::literal_word`)

`src/tools/arith_derive/literal_word.rs` is the pass, not a per-goal tactic:

* `LiteralWordWidth` carries the bit count; `from_bits` accepts 8/16/32/64 and
  refuses any other width by name; `from_type_name` parses `intN`/`wordN`;
  `for_arch` supplies the model's width for an architecture and refuses an
  architecture it does not know.
* `normalise_literal_words(term, width)` rewrites every `val (word <numeral>)`
  to `<numeral> MOD 2^w`. A variable (`val (word i)`) is left alone; a term that
  annotates a different width is a `WidthMismatch` refusal.
* `normalisation_tactic(width)` renders the same rewrite for a goal:
  `REWRITE_TAC[VAL_WORD; DIMINDEX_<w>]`, with a named refusal when the width has
  no `DIMINDEX_*` lemma.

The pass is applied once per goal, before the arithmetic closer, in the x86
zero-trip tail and the derived inner-exit arithmetic. It is gated to `x86` so the
ARM answer stays byte-identical (section 6); the derivation itself is general.

The kernel fact used by the pass:

```
$ cat .bench/xcii425/kernel_fact.ml | .bench/hol-light-stamp3/hol.sh
|- forall k. val (word k) = k MOD 2 EXP 64
HYP_COUNT=0
```

## 3. The pointer-successor identity (`arith_derive::frame`)

`derive_frame_facts` already derives the destination store frame
`word_add (word z) (word (8 * i))`. It now also returns a `PointerSuccessor`
derived from the same frame step:

```
word_add (word_add (word z) (word (8 * i))) (word 8) =
word_add (word z) (word (8 * (i + 1)))
```

`PointerSuccessor::prove_binding` renders it as a kernel-checked universal fact,
emitted once at the head of the body that consumes it:

```
let MADD_POINTER_SUCCESSOR = prove
 (`!z:num i:num.
     word_add (word_add (word z) (word (8 * i))) (word 8) =
     word_add (word z) (word (8 * (i + 1)))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[WORD_ADD_ASSOC; GSYM WORD_ADD] THEN
  REPEAT AP_TERM_TAC THEN ARITH_TAC) in
```

A standalone check of the emitted theorem:

```
|- forall z i.
     word_add (word_add (word z) (word (8 * i))) (word 8) =
     word_add (word z) (word (8 * (i + 1)))
HYP_COUNT=0
GLOBAL_AXIOMS=3
AXIOM_NAMES=|- exists f. ONE_ONE f /\ ~ONTO f |
            |- forall P x. P x ==> P ((@) P) |
            |- forall t. (\x. t x) = t |
```

So the fact is `hyps=0`, mask `[1,2,3]`. It is consumed in two derived places:
the first conjunct of the derived inner-exit arithmetic
(`REWRITE_TAC[MADD_POINTER_SUCCESSOR]` instead of the bare `WORD_ADD` rewrite),
and the zero-trip conservation's first conjunct.

## 4. Emission

```
$ target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii425/x86.answer
wrote .bench/xcii425/x86.answer ... bytes=109078
$ sha256sum .bench/xcii425/x86.answer
8a628acc42a13e3d427175c61c40e66cb6ef6fcff0f97ff54ba3938524d448c7
```

The route record carries the decoded store frame and no literal-width refusal:

```
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
```

## 5. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii425/x86.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii425/sealed
cap.sh: group=668775 rc=0 sampled_group_peak_rss_kb=307660 max_process_vmhwm_kb=307660
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

and in the transcript:

```
===RESIDUAL===
4 subgoals (4 total)
```

The four residuals, measured (`verdict.transcript`):

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit**.
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner **body**.
3. entry `z0` at `pc + 30` — the **zero-trip invariant residue**, six conjuncts,
   still spelling the literal:

   ```
   word_add (word i) (word 1) = word (i + 1) /\
   l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) = 2 EXP 64 * h0 + l0 /\
   (forall t. t < 0 ==> c4 t = 0) /\
   h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\
   word_sub (if … then … else …) (if … then … else …) = word (MIN … - …)
   ```

4. `z0`/`s0 … s18` at `pc + 124` — the **zero-trip store conservation**: the
   pointer successor
   `word_add (word_add (word z) (word (8 * i))) (word 8) =
   word_add (word z) (word (8 * (i + 1)))` and the `CONSERV_ZERO` equation.

The transcript still prints `val (word 0)` in residual 3 and the pointer
identity in residual 4. The emitted tactic places the normalisation before the
zero-trip tail and `REWRITE_TAC[MADD_POINTER_SUCCESSOR]` in the derived
inner-exit arithmetic, but those residuals are produced by the zero-trip
branch's own invariant/exit obligations, not by the guarded tail that carries the
pass. The pass and the fact are therefore emitted and kernel-checked but do not
consume these two residuals in this run.

## 6. Controls

ARM byte-identity (the pass and the successor emission are gated to `x86`):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii425/arm.answer
$ wc -c .bench/xcii425/arm.answer
123568 .bench/xcii425/arm.answer
$ sha256sum .bench/xcii425/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
```

The ARM answer is byte-identical to XCII.423/XCII.424.

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 837 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The new unit tests are the nine in `literal_word` and the two pointer-successor
tests in `frame` (`the_pointer_successor_is_derived_with_the_store_frame`,
`the_pointer_successor_renders_a_checkable_fact`).

Integration tests:

```
$ tools/cap.sh 8G -- cargo test --offline \
    --test xcii185_inner_premises --test xcii210_body --test xcii211_pointers \
    --test xcii212_wiring --test xcii213_body_conjuncts --test xcii214_body_stepper \
    --test xcii219_fail_open --test xcii253_x86_madd_decode \
    --test xcii364_x86_madd_zero_trip --test xcii424_inner_addend
(all: ok)
```

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 7. Hand choices

No `CheckedVerdict` was produced, so `hand_choices` is **not** recomputed. The
record is left at `emitter_reproduces: false`, `hand_choices.count: 18`. The
pointer successor and the literal normalisation are two of the inputs that a
future verdict will retire; they are not evidence of a verdict on their own.

## 8. What is claimed

* **Claimed:** a general, width-checked literal-word pass rewrites
  `val (word k)` to `k MOD 2^w` and renders the HOL rewrite, with named refusals
  for an unknown width or a mismatched annotation; the pointer-successor
  identity is derived by `derive_frame_facts` with the store frame and emitted as
  a kernel fact (`hyps=0`, mask `[1,2,3]`), consumed in the derived inner-exit
  arithmetic and the zero-trip conservation; the ARM answer is byte-identical
  (`123568 B`, `3bee1769…`); 837 library tests, the listed integration tests and
  the kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate,
  `emitter_reproduces: true`, or that the four residuals are closed. The
  residuals measured in section 5 are the exact failure state.
