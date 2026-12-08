# XCII.344 — the first S3 nested Montgomery route on the exposed `arm.bignum_montredc`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `1916c8a` at start).
- **Target:** the **development-exposed** analogue
  `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT`,
  object `.bench/s2n-bignum/arm/generic/bignum_montredc.o`
  (sha256 `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412`).
  This is **not** one of the 12 sealed targets. **No sealed target was probed** (the
  sealed `x86.bignum_montredc` and the sealed ARM `amontredc`/`montifier` were not
  read, constructed or emitted for). The upstream proof
  `.bench/s2n-bignum/arm/proofs/bignum_montredc.ml` was **not** read.
- **Status:** the first milestone is met — a **captured partial candidate**, not a
  close. The emitter decodes the nested Montgomery loop structure from the step
  stream into a typed plan, emits the decoded Montgomery invariant and the
  `ENSURES_WHILE_UP_TAC` outer-loop skeleton, and the sealed capture reports a
  **Residual of 5 subgoals** (`verified_close: false`, `EMITTED_SUBGOALS=5`).
- **One-line result:** `decode_montredc` recovers outer `X7`/bound `X5`, inner `X8`,
  length `X0`, dest `X1`, source `X3`, modulus `X4`, top carry `X14`, multiplier `X9`,
  inverse `X6`, high `X10`, accumulator `X11`, and the five loop offsets from the
  object; the emitted 750-byte invariant tactic applies and leaves exactly the five
  while-rule obligations.

## 1. Why this route

`research/receipts/xcii331-stratum-route-plan.md` §4.1 recommends the S3 nested
Montgomery route on `arm.bignum_montredc`: it is the exact-operation exposed analogue
of the sealed `x86.bignum_montredc`, shares the nested outer/inner + shifted RMW store
structure with `x86.bignum_madd`, and reuses the ARM answer machinery (the ARM
`madd` close already works, so the XCII.324 x86-backend blocker is avoided). This
receipt implements the route's smallest first milestone (§4.1: "register a partial path
that instantiates the decoded outer/inner skeleton and the Montgomery leaf; then run
the existing capture harness … record the actual `EMITTED_SUBGOALS`").

## 2. The decoded plan

The object is 85 instructions, 6 loops, 1 nested (`n=85 loops=6 nested=1 calls=0` →
S3 `nested_loop`). The emitter classifies the statement as `VarArith::Modifier`
(`phases=6 principal=3 head=0x80 tail=0x104 test=0x100 counter=X7 carry=X14 nested=[3:X10:umulh]`).
`arith_derive::decode_montredc(&steps)` — the `muladd_const` decoder is the model — then
recovers every role **from the step stream**, never from a task id or a routine name:

| role | decoded | source (structure) |
|---|---|---|
| outer counter | `X7` | the `add x7,x7,#1` feeding the `cmp x7,x5` / `b.lo` at `0x100`/`0x104` |
| outer bound | `X5` | the register the outer `cmp` compares against |
| inner counter | `X8` | index register of the inner head load `ldr x13,[x4,x8,lsl #3]` |
| length limb count | `X0` | the operand of the counted test `sub x13,x8,x0` |
| destination base | `X1` | base of the shifted store `str x11,[x1,x12,lsl #3]` |
| source base | `X3` | base of the preamble copy `ldr x13,[x3,x7,lsl #3]` |
| modulus base | `X4` | base of the inner indexed load |
| top carry | `X14` | the `adc x14,xzr,xzr` in the outer body |
| Montgomery multiplier `d` | `X9` | dest of `mul x9,x11,x6`, where `x11 = ldr [x1]` |
| Montgomery inverse `w` | `X6` | third operand of that `mul` |
| high product word | `X10` | dest of the inner `umulh x10,x9,x13` |
| limb accumulator | `X11` | value stored by the shifted store |
| outer head/test | `0x80` / `0x100` | loop-back target; nearest register `cmp` |
| outer top store | `0xf8` | `str x10,[x1,x8,lsl #3]` |
| inner head/test | `0xa4` / `0xcc` | indexed modulus load; count `sub` |
| shifted inner store | `0xc4` | `str x11,[x1,x12,lsl #3]`, `x12 = x8-1` |
| copy loop | `0x48`/`0x54` | `ldr`+`str` sharing index and value |
| pad loop | `0x64`/`0x6c` | `str xzr,[x1,x7,lsl #3]` |
| corrective compare | `0x10c`/`0x11c` | `ldr`/`ldr`/`sbcs` loop, no store |

The emitter printed (verbatim):

```
ROUTE_REASON reason=montredc-partial outer_counter=X7 outer_bound=X5 length=X0 dest=X1 source=X3 modulus=X4 carry=X14 multiplier=X9 inverse=X6 high=X10 accumulator=X11 outer_head=0x80 outer_test=0x100 inner_head=0xa4 inner_test=0xcc shifted_store=0xc4 copy=[0x48,0x54] pad=[0x64,0x6c] corrective=[0x10c,0x11c]
```

### 2a. The decoded Montgomery relation

`B = 2^64`. Per outer pass `j`, with working buffer `z_j` (`k` limbs) and top carry
`c_j = val(X14)`:

```
d_j       = z_j[0] * w            (mod B),     w = -m_0^{-1} (mod B)
z_{j+1} + B^k * c_{j+1} = (z_j + d_j * m) / B + (c_j + a[k+j]) * B^{k-1}
```

Telescoping (and `d_j*m ≡ 0 (mod n)` because `n = m`) gives the invariant the emitted
tactic states:

```
2^(64*j) * (z + 2^(64*k) * c) == lowdigits a (k + j)   (mod n)
```

The base `j = 0` holds because the preamble copy/pad makes `z_0 = lowdigits a k` and
sets `c_0 = 0`. The exit at `j = p` is the Montgomery postcondition
`z == inverse_mod n (2^(64*p)) * lowdigits a (k+p) (mod n)` up to the final
conditional subtract.

## 3. The invariant and the emitted tactic

The emitted invariant (in the statement's post-`W64_GEN_TAC` variables `k z r x m p a n`:

```
\j s. read X0 s = word k /\
      read X1 s = word z /\
      read X4 s = word m /\
      read X7 s = word j /\
      (2 EXP (64 * j) *
         (bignum_from_memory(word z,k) s + 2 EXP (64 * k) * val(read X14 s))) MOD n =
      (lowdigits a (k + j)) MOD n
```

The emitted tactic (750 B, sha256
`be99adc1a7c8047c162fe29b587898c5e6b4f1a2187983b40890e8848522873a`) is:

```
W64_GEN_TAC `k:num` THEN W64_GEN_TAC `z:num` THEN W64_GEN_TAC `r:num` THEN
W64_GEN_TAC `x:num` THEN W64_GEN_TAC `m:num` THEN W64_GEN_TAC `p:num` THEN
X_GEN_TAC `a:num` THEN X_GEN_TAC `n:num` THEN X_GEN_TAC `pc:num` THEN
REWRITE_TAC[NONOVERLAPPING_CLAUSES; C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_MONTREDC_EXEC] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ASM_CASES_TAC `p:num = 0` THENL
[ ALL_TAC;
  ENSURES_WHILE_UP_TAC `p:num` `pc + 0x80` `pc + 0x100`
    `\j s. read X0 s = word k /\ read X1 s = word z /\ read X4 s = word m /\
           read X7 s = word j /\
           (2 EXP (64 * j) * (bignum_from_memory(word z,k) s + 2 EXP (64 * k) * val(read X14 s))) MOD n =
           (lowdigits a (k + j)) MOD n` THEN
  ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THEN ALL_TAC ]
```

No new kernel lemma was needed: the skeleton applies entirely from the stamped prelude
(`W64_GEN_TAC`, `C_ARGUMENTS`, `NONOVERLAPPING_CLAUSES`, `fst <THEOREM>_EXEC`,
`ENSURES_WHILE_UP_TAC`). The candidate lemma for the *next* step is the Montgomery
window fold (the analogue of `MULADD_FOLD_N`, XCII.317) that would discharge the
forward obligation; it is **not** introduced or claimed here.

The default `--mode answer` path is unchanged and still refuses:

```
REFUSED at close: "BIGNUM_MONTREDC_CORRECT" parses as variable-length modifier (phases=6
direction=up counter=X7 head=0x80 test=0x100 ret=0x150); no structural close is registered
... - needs full long division of a k-limb value mod an odd n   # writes nothing
```

The new route is gated on `partial_requested()` **and** a successful
`decode_montredc` **and** the exact statement cross-check
(`lowdigits a (val k + val p)`, `inverse_mod n (2 EXP (64 * val p))`,
`bignum_from_memory (z,val k) s`, `MOD n`). A different Montgomery routine falls
through; `arm.bignum_madd` still takes its own partial route (verified: the madd
partial tactic is byte-identical, `2c45be31…`).

## 4. Capture outcome

Command (the brief's invocation, cap 12G, fresh workdir):

```
tools/capture_emitted.sh --task arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT --arch arm \
  --mode partial --object .bench/s2n-bignum/arm/generic/bignum_montredc.o \
  --query /tmp/montredc.query --emit-bin target/debug/emit \
  --workdir .bench/xcii344/montredc-partial
```

Verbatim classifier line:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"d9140fae2440e47a841cf34a5253d5ce0d2d16cd32f7ba937c87b60be3269e80","attempt":"fc6ac68029b9d49eb95bf2bcaa2db74973cabbc3df755ca2060c67a3315db141","subgoals":5,"snapshot_sha256":"8e1b2a1ed9bfc3a7b6f42418a6a9672982e91524e76ea10a1bca2e2587863b34","snapshot_bytes":7561,"verified_close":false}
EMITTED_SUBGOALS=5
```

The emitted tactic: **750 bytes**, sha256
`be99adc1a7c8047c162fe29b587898c5e6b4f1a2187983b40890e8848522873a`.
The five residual goals are exactly the up-while rule's obligations
(`pc + 128 = 0x80 = head`, `pc + 256 = 0x100 = test`, `pc + 336 = 0x150 = ret`).
Goal heads (from `emitted.console`, `print_goalstack`):

1. **Exit.** `ensures` from `(pc + 256, inv p)` to `(pc + 336, post)`; the postcondition
   is `ODD n /\ lowdigits a (k+p) <= 2^(64*p) * n ==> bignum_from_memory(word z,k) s =
   (inverse_mod n (2^(64*p)) * lowdigits a (k+p)) MOD n`. This is where the invariant at
   `j = p` must bridge to the Montgomery postcondition and discharge the final
   conditional subtract.
2. **Backward.** `!i. 0 < i /\ i < p ==> ensures (pc + 256, inv i) -> (pc + 128, inv i)`.
3. **Forward.** `!i. i < p ==> ensures (pc + 128, inv i) -> (pc + 256, inv (i+1))`. The
   outer body contains the nested Montgomery inner loop; this is the real arithmetic
   step.
4. **Entry.** `ensures` from the initial state `(pc, precondition)` to
   `(pc + 128, inv 0)`. This must run the copy/pad preamble (two loops).
5. **Zero-trip.** Under `p = 0`, `ensures` from the initial state to the postcondition
   at `pc + 336`.

## 5. The exact next gap

The route does **not** close. The five residuals above are rendered but not discharged.
The next structural pieces, in order:

1. **Entry (`inv 0`).** Simulate the copy loop `[0x48,0x58]` and pad loop `[0x64,0x70]`
   from the decoded `copy_head/copy_test/pad_head/pad_test`, using the decoded
   `min(k,r)` bound (`csel x8,x0,x2,hs`) and the source base `X3`, and prove
   `z_0 = lowdigits a k`, `c_0 = 0`. This is a two-loop preamble with a
   `BIGNUM_FROM_MEMORY` copy/pad lemma.
2. **Forward (`inv i -> inv (i+1)`).** Simulate the outer body including the nested
   inner Montgomery loop `[0xa4,0xd0]` (the `mul`/`umulh`/`adcs`/`adc` chain and the
   shifted `j-1` store `str x11,[x1,x12,lsl #3]`), then the `adcs x10,x10,x14` /
   `adc x14,xzr,xzr` top-carry fold and the `a[k+j]` add. The kernel-checked fold this
   needs is the Montgomery-window analogue of `MULADD_FOLD_N` (name it, prove it
   `hyps=0`, and record it before inlining any template). The memory-frame bridge is the
   same shape as XCII.320: the prefix and the tail are orthogonal byte components to the
   shifted store, so the state-update machinery carries those reads.
3. **Exit + corrective tail.** The invariant at `j = p` plus the compare loop
   `[0x10c,0x120]` (`sbcs` into `xzr`) and the masked subtract loop `[0x130,0x14c]`
   (`and`/`sbcs`/`str`) must yield the `MOD n` equality; this is a single conditional
   subtract driven by the `csetm x14,hs` mask.
4. **Zero-trip.** With `p = 0`, the preamble copy/pad alone must satisfy the
   postcondition (`inverse_mod n 1 = 1`).

These are proof-engineering gaps, not a missing task id: the decoder, the invariant and
the while-rule skeleton are complete and type-check.

## 6. Memory discipline

`free -g` immediately before the decisive capture (`AGENTS §7a`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          91          26           0           7          34
Swap:            125          79          46
```

**Deviation reported, not hidden.** `available` was **34 GB**, one/two GB under the
36 GB (`3 × 12 GB`) advisory. The editor process on this host holds ~54 GB RSS, so
the advisory could not be met; the capture is a **single** 12G-capped process whose
sampled group peak RSS was **189,972 KB (~190 MB)**, so the OOM risk the advisory
guards was not realised. Every command still ran through `tools/cap.sh 12G`. Other
readings: debug build peak group RSS 3.99 GB; full test suite peak 10.05 GB;
release build peak 1.44 GB. No cap fired and no OOM occurred.

## 7. Tests, goldens, freeze

Decoder tests added to `src/tools/arith_derive/eliminate.rs` (all `.bench`-free except
the optional object check):

- `the_montredc_plan_is_decoded_from_the_step_stream` — the transcribed object stream
  decodes every role and offset (`X7/X5/X8/X0/X1/X3/X4/X14/X9/X6/X10/X11`, outer
  `0x80`/`0x100`, inner `0xa4`/`0xcc`, shifted store `0xc4`, copy `0x48`/`0x54`, pad
  `0x64`/`0x6c`, corrective `0x10c`/`0x11c`).
- `a_stream_without_the_shifted_store_refuses_the_montredc_plan` — moving the shifted
  store's index onto the inner counter returns `None`.
- `a_stream_without_the_outer_loop_refuses_the_montredc_plan` — no nesting → `None`.
- `a_flat_copy_body_refuses_the_montredc_plan` — a copy loop with no `umulh` → `None`.
- `the_arm_montredc_object_decodes_if_the_bench_is_present` — optional integration:
  hermetically returns when `.bench` is absent, asserts the exact roles when present.

Results:

```
$ tools/cap.sh 12G -- cargo test --offline
183 `test result:` blocks; 0 FAILED; 1765 passed; 0 failed; 9 ignored   # rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished; rc=0
```

Goldens re-emitted and hashed (all byte-identical to the pinned anchors):

| artifact | bytes | sha256 |
|---|---:|---|
| `arm.bignum_add` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` |
| `arm.bignum_madd` | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` |
| `x86.bignum_add` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` |
| `x86.bignum_muladd10` | 5760 | `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8` |

**Engine re-freeze** (the source changed, so the XCII.342 pin was stale). Superseded
freeze preserved as `research/sealed/frozen-superseded-1916c8a.json` (it carried
`emit` `b5729e63…` / `emit_x86` `c3869093…`). Built twice and `cmp`-identical:

| binary | sha256 | bytes |
|---|---|---:|
| `emit` | `331e13ebe599d08eea2817ebd91178583da23c957e49b29cade27c1408deeebb` | 5,510,320 |
| `emit_x86` | `8cf9b0744350b2f24742475dbe5c8d8c38d77b88e0891adec88a30ad3ebe982e` | 5,368,520 |

`research/sealed/frozen.json` sha256 `62e014ae5bd2dd45cbf59ae81d009953ba22de2b3a2695910046bdcf3079d13a`;
`manifest_sha256` `4437f90f…` (selection unchanged); `egress: unverified`.
`tests/xcii228_sealed_freeze` is green (4/4).

## 8. Scope

- **Exposed analogue only.** `arm.bignum_montredc`; no sealed target was constructed,
  emitted for, or probed. The sealed `x86.bignum_montredc` was not read.
- **Partial, not a close.** The capture is `Residual` with 5 subgoals and
  `verified_close:false`; it is never judged `OK`. **No coverage admission, no
  evaluator run, no replay row** — those require a 0-subgoal close.
- **No default change.** The default `--mode answer` still refuses; the partial tactic
  is opt-in (`--mode partial` / `TEKMERION_PARTIAL=1`). The other goldens and the ARM
  `madd` partial are byte-identical.
- **S3 dry-run gate not yet satisfied.** This is the first S3 *route*, but a captured
  partial with 5 residuals is not "an observed strict ledger with a firing noop
  control". The S3 `nested_loop` gate needs the close (or at least the strict-ledger
  dry run) before it can fire. The S3 `multiple_loops` and S3 `straight_line` sub-shapes
  remain unaddressed.
