# XCII.318 — a typed `MulAddConst` partial route on the exposed x86 analogue

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `a3eb38f` or later).
- **Target:** the development-exposed analogue `x86.bignum_muladd10` only. **No sealed
  target was run** (binding no-probe rule, `research/protocols/tekmerion-sealed.md` §13).
- **Status:** partial route only. The default path still refuses (`rc=1`, no output); no
  coverage, threshold, freeze, sealed artifact or golden was changed.
- **Result in one line:** the emitter decodes the loop plan, emits the `MULADD_FOLD_N`
  invariant and the `ENSURES_WHILE_UP_TAC` skeleton under `--mode partial` (1575 B), and the
  capture reports a **Residual of 5 subgoals** (`verified_close: false`).

## 1. Purpose and scope

`x86.bignum_muladd10` is the exposed analogue of the sealed ARM `muladd10`. It parses as
`VarArith::MulAddConst` and, on the default path, refuses with

```
REFUSED at close: "BIGNUM_MULADD10_CORRECT" parses as variable-length muladd_const (...);
no structural close is registered [...] - needs a per-limb multiply-by-small-constant plus
addend with a high-digits carry return
```

This receipt records a **typed partial route**: the decoded plan, the loop invariant that the
kernel-checked fold `MULADD_FOLD_N` (XCII.317, `tools/muladd_check.ml`) instantiates, an
emitted `--mode partial` tactic, and the measured residual. It is **not** a closure and never
claims an `OK`; the default path and coverage are untouched.

## 2. The decoded plan

The loop body (trimmed object, `endbr64` dropped; offsets are relative to the trimmed
constant, `head = 0x11`, `test = 0x29`, `tail = 0x2c`, `ret = 0x31`):

```
0x11  mov  rax, qword ptr [rsi+r8*8]   ; h = z[i] (original)
0x15  mul  r9                          ; rdx:rax = 10 * h        (r9 = 10, from 0x0b mov r9d,0xa)
0x18  add  rax, rcx                    ; low = (10h)lo + carry
0x1b  mov  qword ptr [rsi+r8*8], rax   ; z[i] = low
0x1f  adc  rdx, 0x0                    ; carry_hi += CF
0x23  mov  rcx, rdx                    ; carry = (10h + carry) div B
0x26  inc  r8
0x29  cmp  r8, rdi
0x2c  jb   0x11
```

`arith_derive::decode_muladd_const(&steps)` recovers every role from the step stream (never
from a task id or a routine name) and the partial path cross-checks it against the parsed
statement:

| role | decoded | source |
|---|---|---|
| counter | `R8` | the `inc` whose `cmp` feeds the loop-back `jb` targeting the load |
| base | `RSI` | indexed load/store operand `[rsi+r8*8]`; equals the statement destination |
| stride | `8` | index scale in `[rsi+r8*8]` |
| multiplier | `10` | immediate of `mov r9d, 0xa` seeding `mul r9` |
| multiplier register | `R9` | the `mul` operand |
| carry | `RCX` | the `add rax, rcx` operand; updated by `mov rcx, rdx` |
| accumulator / low | `RAX` | the load destination and store source |
| high word | `RDX` | the `adc rdx, 0x0` destination |
| addend | `RDX` | source of the pre-loop `mov rcx, rdx`; equals the third `C_ARGUMENT` (`d`) |
| return register | `RAX` | the post-loop `mov rax, rcx` |
| exit offset | `0x31` | the statement (`pc + 0x31`), equal to the decoded `ret` |

Emitter diagnostic (stdout, verbatim):

```
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 invariant=\i s. read RDI s = word k /\ read RSI s = z /\ read R9 s = word 10 /\ read R8 s = word i /\ 2 EXP (64 * i) * val(read RCX s) + bignum_from_memory(z,i) s = 10 * lowdigits n i + d /\ bignum_from_memory(word_add z (word (8 * i)),k - i) s = highdigits n i
PARTIAL_OMITTED form=muladd_const markers=[zero-trip; InductiveStep(fold via MULADD_FOLD_N); LoopExit(lowdigits/highdigits split)@0x31] reason=the per-limb fold induction and the post-loop digit split are not rendered
```

## 3. The invariant

The invariant is the fold `MULADD_FOLD_N` at index `i`, with the original limbs
`h j = bigdigit n j` and the stored digits `s j`:

```text
10 * (Σ_{j<i} B^j h_j) + val d  =  (Σ_{j<i} B^j s_j) + B^i * carry
```

written in the emitter's statement variables (`n` is the pre-state value,
`k` the limb count, `z` the destination, `d` the addend):

```text
\i s. read RDI s = word k /\
      read RSI s = z /\
      read R9 s = word 10 /\
      read R8 s = word i /\
      2 EXP (64 * i) * val(read RCX s) + bignum_from_memory(z,i) s = 10 * lowdigits n i + d /\
      bignum_from_memory(word_add z (word (8 * i)),k - i) s = highdigits n i
```

This is exactly the invariant a complete close would need: at `i = k` it gives
`10 * n + d = z_final + B^k * carry`, i.e.
`z = lowdigits (10*n + d) k` and `C_RETURN = word (highdigits (10*n + d) k)`.

## 4. The emitted partial tactic

Command (exactly as specified in the brief):

```
target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
  --query /tmp/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
  --mode partial --out /tmp/muladd10.partial
# rc=0; wrote /tmp/muladd10.partial mode=partial ... bytes=1575
```

- **Size:** 1575 bytes.
- **sha256:** `70610bf86abe1e69369b90338b11c80bc3291fc579cea7dde3d40a6e5de81814`.
- **Local helper block:** the kernel-checked `MULADD_FOLD_N` statement and its
  `MULADD_FOLD_N_AUX`-based proof are copied verbatim from `tools/muladd_check.ml` into a HOL
  comment header, so the tactic remains a raw expression that the residual driver applies
  inside `e ( ... )`, and the capture loads the same lemma file with `--lemmas`.
- **Markers (explicit residual names):**
  - `(* marker: the zero-trip case k = 0 is left as a residual *)`
  - `(* marker: the per-limb induction instantiates MULADD_FOLD_N; the exit split into
    lowdigits/highdigits is the residual *)`
- **Skeleton:** `W64_GEN_TAC`/`X_GEN_TAC` intro (pointer `z:int64`, `k`/`d` word→num),
  `REWRITE_TAC[NONOVERLAPPING_CLAUSES; C_ARGUMENTS; C_RETURN; SOME_FLAGS]`,
  `BIGNUM_TERMRANGE_TAC`, `ASM_CASES_TAC k = 0`, then
  `ENSURES_WHILE_UP_TAC \`k:num\` \`pc + 0x11\` \`pc + 0x29\` \`<invariant>\``, followed by
  `ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THEN ALL_TAC`.

The emitted tactic body (helper comment elided):

```text
W64_GEN_TAC `k:num` THEN X_GEN_TAC `z:int64` THEN W64_GEN_TAC `d:num` THEN
X_GEN_TAC `n:num` THEN X_GEN_TAC `pc:num` THEN
REWRITE_TAC[NONOVERLAPPING_CLAUSES; C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
BIGNUM_TERMRANGE_TAC `k:num` `n:num` THEN
ASM_CASES_TAC `k:num = 0` THENL
[ ALL_TAC;
  ENSURES_WHILE_UP_TAC `k:num` `pc + 0x11` `pc + 0x29`
    `\i s. ... <invariant> ...` THEN
  ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THEN ALL_TAC ]
```

### 4a. Harness change

`tools/capture_emitted.sh` previously asked the emitter with `--task` only. On the partial
path it now forwards the same `--object`/`--query`/`--theorem` the capture binds (and `--op`
as the object stem without `bignum_`), so the emitter is object-driven and does not depend on
a problem-set lookup. This shifted one pinned fail-open site in
`tests/xcii232_lint_gate.rs` from line 210 to 215; the site, its `|| true` guard and its
inline reason are unchanged, and `EXPECTED_ALLOWED` was updated to 215. (The historical
`xcii232-lint-and-numbers.md` line-210 record refers to the pre-XCII.318 revision.)

## 5. Capture residual

```
tools/capture_emitted.sh --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --arch x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o --query /tmp/muladd10.query \
  --mode partial --emit-bin target/debug/emit_x86 --lemmas tools/muladd_check.ml
```

Verbatim classifier line:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"6a17c23d13da84cedb25d9790177dcca95cbaa01f18ec797f87e181abce910f4","attempt":"995d65a7182fb421b70a08f0a7c76d670acd36819f37989fe9763503f30d2615","subgoals":5,"snapshot_sha256":"2df485b6915ad9db048a50b8e850a4e3fe419cc003abe3cdd5a8f7a3ed5b5b86","snapshot_bytes":5626,"verified_close":false}
EMITTED_SUBGOALS=5
```

`free -g` immediately before the run: total 125, used 64, free 55, buff/cache 6, available 61
(the internal `cap.sh 12G` bound the capture).

The 5 residual goals are the while-rule's own obligations. The goal heads follow
(`print_goalstack`; `pc + 41 = 0x29 = test`, `pc + 17 = 0x11 = head`, `pc + 49 = 0x31 = exit`):

1. **Exit / `lowdigits`–`highdigits` split.** Pre `read RIP s = word (pc + 41)` with the
   invariant at `k`; post `read RIP s = word (pc + 49) /\ bignum_from_memory (z,k) s =
   lowdigits (10*n + d) k /\ read RAX s = word (highdigits (10*n + d) k)`.
2. **Backward step.** `forall i. 0 < i /\ i < k /\ ... ==> ensures ... (RIP = pc+41,
   inv i) ... (RIP = pc+17, inv i)`.
3. **Forward step.** `forall i. i < k /\ ... ==> ensures ... (RIP = pc+17, inv i) ...
   (RIP = pc+41, inv (i+1))`. This is where `MULADD_FOLD_N` folds one limb.
4. **Entry / base case.** Pre (initial state, `RIP = pc`) → post `RIP = pc+17` with `inv 0`.
5. **Zero-trip case.** Pre (initial state) → post the final `lowdigits`/`highdigits`
   postcondition, under `k = 0`.

The first goal, verbatim from `emitted.console`:

```
`ensures x86
 (\s.
      bytes_loaded s (word pc) (BUTLAST bignum_muladd10_tmc) /\
      read RIP s = word (pc + 41) /\
      read RDI s = word k /\
      read RSI s = z /\
      read R9 s = word 10 /\
      read R8 s = word k /\
      2 EXP (64 * k) * val (read RCX s) + bignum_from_memory (z,k) s =
      10 * lowdigits n k + d /\
      bignum_from_memory (word_add z (word (8 * k)),k - k) s = highdigits n k)
 (\s.
      read RIP s = word (pc + 49) /\
      bignum_from_memory (z,k) s = lowdigits (10 * n + d) k /\
      read RAX s = word (highdigits (10 * n + d) k))
 (MAYCHANGE [RIP; RDI; RAX; RCX; RDX; R8; R9] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (z,k)])`
```

**How far the route gets:** the decoder and invariant are complete and type-check; the
`ENSURES_WHILE_UP_TAC` skeleton applies and leaves exactly the four loop obligations plus the
zero-trip obligation. The residual is the **per-limb fold discharge** (the forward step, where
`MULADD_FOLD_N`'s hypotheses — the digit/carry recurrences — are established from the decoded
`mul`/`add`/`adc`/`mov` sequence) and the **exit arithmetic** (`lowdigits`/`highdigits` from
`10*n + d = z + B^k·carry`). Those are not rendered in this pass.

## 6. Tests

New unit tests (in `src/tools/arith_derive/eliminate.rs`, all `.bench`-free):

- `the_muladd_const_plan_is_decoded_from_the_step_stream` — the synthetic 16-step sequence
  matching the object: counter `R8`, base `RSI`, stride `8`, multiplier `10`, mult reg `R9`,
  carry `RCX`, addend `RDX`, result `RAX`, and every decoded step index.
- `the_multiplier_is_read_from_the_seeding_mov` — a different seed (`mov r9, 0x3`) decodes to
  `3`, so the multiplier is not assumed to be `10`.
- `a_mov_only_body_refuses_the_muladd_const_plan` — a bare load/store copy (`mov` only) → `None`.
- `a_missing_loop_back_branch_refuses_the_muladd_const_plan` — dropping the `jb` → `None`.
- `the_x86_muladd10_object_decodes_if_the_bench_is_present` — optional integration check:
  returns cleanly if `.bench` is absent, asserts the exact roles when it is present.

Results (from `/tmp/cargo_test_full2.log`):

```
$ cargo test --offline      # rc=0
183 `test result:` blocks ; 0 `FAILED` ; 1742 passed ; 0 failed
```

All six new/related `eliminate` tests ran `ok`, including the optional object check.

## 7. Default path and goldens

The default `muladd_const` path is unchanged and still refuses:

```
$ target/debug/emit_x86 --object .bench/.../bignum_muladd10.o --query /tmp/muladd10.query \
    --theorem BIGNUM_MULADD10_CORRECT --op muladd10 --out /tmp/muladd10.default
REFUSED at close: "BIGNUM_MULADD10_CORRECT" parses as variable-length muladd_const (...)
-needs a per-limb multiply-by-small-constant plus addend with a high-digits carry return
# rc=1; no output file written
```

`git status` shows only the five intended files; no golden or `.bench` artifact is modified or
committed. Baseline (`HEAD a3eb38f`) default emission is byte-identical because the partial
branch is gated on the opt-in `TEKMERION_PARTIAL` / `--mode partial` only.

## 8. Acceptance commands

```
tools/cap.sh 12G -- cargo build --offline          # rc=0
tools/cap.sh 12G -- cargo test  --offline          # rc=0; 183 blocks; 0 FAILED; 1742 passed
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings   # rc=0
```

## 9. Scope

- **Exposed analogue only.** `x86.bignum_muladd10`; no sealed target was run (no `muladd10`,
  no sealed manifest, no evaluator on a sealed row).
- **No default change.** `muladd_const` still refuses; the partial tactic is opt-in.
- **No coverage change.** Coverage stays **254/898** (dependency-closed 254/254); no theorem,
  evaluator `OK`, freeze or manifest was produced or altered.
- **Residual, not a closure.** The capture outcome is `Residual` with `verified_close:false`
  and 5 subgoals; it is never judged `OK`.
