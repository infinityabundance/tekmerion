# XCII.84 — the certified single-limb transition (T8.2.1) and the `CarryEncoding` (T8.1.5); `arm.bignum_add` still obstructed at `InductiveStep(main)`

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `06be79e`
  (`git --no-pager log --oneline -1` at start:
  `06be79e (HEAD -> staging, origin/staging) XCII.83: record the final gate runs on the committed tree`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, used 100, free 22,
  **available 24 GB**; project volume 172 G free. The cap was
  `min(12 G, floor(24/3) G)` = **8 G**. Every inline, native compile, link,
  kernel run, loop attempt, test, clippy, contract and sweep ran through
  `tools/cap.sh --timeout <s> 8G --`, one at a time, with
  `CARGO_PROFILE_{TEST,DEV}_DEBUG=0` for the Rust builds. At receipt-writing
  time `free -g` reports available 13 GB; no further heavy run was made.
- **Result (honest).**
  - **Part 1 is complete and kernel-checked.** `tools/single_limb_check.ml`
    proves the addition and subtraction transitions in both requested
    orientations, each of the four operand-availability cases as its own
    theorem, and the `CarryEncoding` identities — **14 theorems, every one
    `hyps=0`**, under the standard three axioms (`check_axioms ()` passed).
  - **`CarryEncoding` (T8.1.5) is implemented and tested.** The enum and its
    derivation from the decoded form and the carry register are in
    `proof_ir::CarryEncoding`/`carry_encoding`; the tail and partial renderers
    use it; the unit test passes.
  - **Part 2 did not close.** `arm.bignum_add` still refuses at
    **`InductiveStep(main)`**. The emitter now records, per phase, the exact
    Part-1 theorem that the step instantiates (`SINGLE_LIMB_STEP …`), but the
    surrounding principal body is not generated. The precise obstruction is
    different from XCII.77's wording: the partial candidate induces over `m`
    (the `--count` symbol) while the decoded principal phase is bounded by
    `MIN(m,n)` (`SINGLE_LIMB_STEP phase=main … upper=MIN (m) (n)`), and the
    `ENSURES_*` decomposition (clamp preamble, branch case split, six-step
    simulation, pointer difference, three-exit disjunction) is not rendered
    (§5). No answer SHA-256 exists; the trajectory is in §6.
  - **Non-regression:** **247** `official_accepted` rows, `MATCH=243`,
    `MISMATCH=4` (the four p25519 identities, each `got` = its recorded
    previous answer), `EMIT_FAILED=0`. The two `superseded` `madd` rows stay
    superseded and still refuse by name (§8).

## 1. Part 1 — the kernel theorems (`tools/single_limb_check.ml`)

The decoded accumulator step is the same relation `derive::default_semantics()`
and `derive::x86_semantics()` classify in XCII.83 (`adcs`/`adc` →
`Form::Add`, `sbcs`/`sbc`/x86 `sbb` → `Form::Sub`, both `reads_carry` /
`writes_carry`). The kernel forms are the s2n-bignum accumulator lemmas
`ACCUMULATE_ADC` and `ACCUMULATE_SBB` (`common/misc.ml`) — the same relations
the simulator's own proofs use. No new machine model was introduced.

Addition (`B = 2^64`), with `z` the decoded word result and `c'` the decoded
carry:

```
SINGLE_LIMB_ADD_BOTH   !x y c. val z + B*[B <= val x + val y + c] = val x + val y + c
SINGLE_LIMB_ADD_FIRST  !x c.  val z + B*[B <= val x + c]            = val x + c        (y = 0)
SINGLE_LIMB_ADD_SECOND !y c.  val z + B*[B <= val y + c]            = val y + c        (x = 0)
SINGLE_LIMB_ADD_NEITHER !c.   val z + B*[B <= c]                    = c                (x = y = 0)
```

Subtraction, in the requested orientation `z - B*beta' = a - b - beta`
(`int`), plus the decoded accumulator form:

```
SINGLE_LIMB_SUB_ACCUM   val z + val y + beta = val x + B*beta'
SINGLE_LIMB_SUB_BOTH    val z - B*beta' = val x - val y - beta
SINGLE_LIMB_SUB_FIRST   val z - B*beta' = val x - beta              (y = 0)
SINGLE_LIMB_SUB_SECOND  val z - B*beta' = 0 - val y - beta          (x = 0)
SINGLE_LIMB_SUB_NEITHER val z - B*beta' = 0 - 0 - beta              (x = y = 0)
```

`beta' = [val x < val y + beta]` is the mathematical borrow. The two
architectures differ only in how that value is stored, which is §3.

### Actual kernel output

```
$ cd .bench/s2n-bignum
$ HOLLIGHT_DIR=$PWD/../hol-light tools/cap.sh --timeout 900 8G -- \
    ocaml ../hol-light/inline_load.ml ../../tools/single_limb_check.ml \
      /mnt/1tb_kingston/Tekmerion/.bench/xcii84/single_inlined.ml
rc=0
$ cd /mnt/1tb_kingston/Tekmerion/.bench/xcii84
$ tools/cap.sh --timeout 1800 8G -- \
    /mnt/1tb_kingston/Tekmerion/.bench/hol-light/hol.sh compile single_inlined.ml
cap.sh: group=3901076 rc=0 sampled_group_peak_rss_kb=1617636 max_process_vmhwm_kb=1553144
$ tools/cap.sh --timeout 900 8G -- \
    /mnt/1tb_kingston/Tekmerion/.bench/hol-light/hol.sh link single_inlined.cmx -o single.exe
cap.sh: group=3902375 rc=0 sampled_group_peak_rss_kb=31208 max_process_vmhwm_kb=21908
$ tools/cap.sh --timeout 900 8G -- ./single.exe
SINGLE_LIMB_ADD_BOTH hyps=0
SINGLE_LIMB_ADD_FIRST hyps=0
SINGLE_LIMB_ADD_SECOND hyps=0
SINGLE_LIMB_ADD_NEITHER hyps=0
SINGLE_LIMB_SUB_ACCUM hyps=0
SINGLE_LIMB_SUB_BOTH hyps=0
SINGLE_LIMB_SUB_FIRST hyps=0
SINGLE_LIMB_SUB_SECOND hyps=0
SINGLE_LIMB_SUB_NEITHER hyps=0
CARRY_ENCODING_BOOLEAN_FLAG hyps=0
CARRY_ENCODING_INVERTED_BOOLEAN_FLAG hyps=0
CARRY_ENCODING_WORD_VALUE hyps=0
CARRY_ENCODING_ARM_SBCS hyps=0
CARRY_ENCODING_X86_SBB hyps=0
===SINGLE_LIMB_OK===
cap.sh: group=3902435 rc=0 sampled_group_peak_rss_kb=144040 max_process_vmhwm_kb=144040
```

`check_axioms ()` is called before the marker; it accepts only
`INFINITY_AX`, `SELECT_AX`, `ETA_AX`. The marker is printed only when
`List.for_all (fun (_, th) -> hyp th = [])` holds.

## 2. What was consulted (no upstream proof body emitted)

- `derive::default_semantics()` / `derive::x86_semantics()` and
  `x86_cf_meaning()`: the formal source of the add/sub form and the
  carry/borrow meaning (the same source XCII.83 used).
- `common/misc.ml`: `ACCUMULATE_ADC`, `ACCUMULATE_ADC_0`, `ACCUMULATE_SBB`,
  `ACCUMULATE_SBB_RZERO`, `ACCUMULATE_SBB_LZERO` — upstream **library
  lemmas**, cited, not proof scripts.
- `Library/words.ml`: `VAL_WORD_BITVAL`, `VAL_WORD_NEG`, `WORD_ADD_0`,
  `WORD_NEG_0`, `VAL_WORD_0`, `VAL_WORD_1`.
- The human proofs `.bench/s2n-bignum/arm/proofs/bignum_add.ml`,
  `arm/proofs/bignum_sub.ml`, `x86/proofs/bignum_sub.ml` were read **only** to
  learn the flag conventions (ARM `SBCS` writes no-borrow in C; x86 `SBB`
  writes the borrow in CF; the x86 routine materialises the return in RAX with
  `SBB r,r` + `NEG`) and to confirm which accumulator lemma each uses. **No
  tactic text from any human proof is emitted or transcribed.**

## 3. `CarryEncoding` (T8.1.5)

`src/tools/proof_ir.rs`:

```rust
pub enum CarryEncoding {
    BooleanFlag,
    InvertedBooleanFlag,
    WordValue { width: usize },
}
pub fn carry_encoding(arch: &str, subtracts: bool, register: &str) -> CarryEncoding
```

The derivation is from the decoded form and the register's role: a non-`CF`
register is a word value; on ARM a subtraction flag is no-borrow, so its
mathematical borrow is the complement; every addition and every x86
subtraction flag is the value itself. The renderers use it
(`CarryEncoding::to_hol_in`): `bitval(read CF s)`, `bitval(~read CF s)`, or
`val(read RAX s)`.

Kernel witnesses (`hyps=0`):

```
CARRY_ENCODING_BOOLEAN_FLAG            !c. val(word(bitval c):int64) = bitval c
CARRY_ENCODING_INVERTED_BOOLEAN_FLAG   !c. bitval(~c) = 1 - bitval c
CARRY_ENCODING_WORD_VALUE              !c. val(word_neg(word(bitval c)):int64) + bitval c
                                           = 2 EXP 64 * bitval c
CARRY_ENCODING_ARM_SBCS                !x y b. bitval(~(val x < val y + bitval b))
                                           = 1 - bitval(val x < val y + bitval b)
CARRY_ENCODING_X86_SBB                 !x y b. bitval(val x < val y + bitval b)
                                           = bitval(val x < val y + bitval b)
```

The last two state the two decoded step encodings; the `WordValue` identity is
the x86 `SBB r,r` mask relation (`val(-borrow) + borrow = B*borrow`). The
routine's final `NEG` leaves the borrow itself in `RAX`, so the returned word
value is the mathematical borrow (the same identity `CARRY_ENCODING_BOOLEAN_FLAG`
applied to a word register). Wired into `TailStep::conservation` and the partial-invariant
renderer; the subtraction partial invariant is now
`bignum = lowdigits a - lowdigits b + B * borrow` instead of the addition
prefix.

### Test (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 \
    tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib proof_ir::tests::
running 9 tests
test tools::proof_ir::tests::carry_encoding_is_derived_from_the_decoded_form_and_register_role ... ok
...
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 381 filtered out
cap.sh: group=3903614 rc=0 sampled_group_peak_rss_kb=1083472 max_process_vmhwm_kb=1092040
```

## 4. Part 2 — the per-phase instantiation the emitter now records

`lower_arith_close` emits one `SINGLE_LIMB_STEP` record per phase. The
availability is read from the phase relation's limb terms; the theorem named
is the Part-1 theorem for that case. From the `arm.bignum_add` partial probe
(verbatim):

```
SINGLE_LIMB_STEP phase=main availability=both theorem=SINGLE_LIMB_ADD_BOTH carry=CF encoding=BooleanFlag lower=0 upper=MIN (m) (n)
SINGLE_LIMB_STEP phase=tail availability=first theorem=SINGLE_LIMB_ADD_FIRST carry=CF encoding=BooleanFlag lower=MIN (m) (n) upper=m
SINGLE_LIMB_STEP phase=pad availability=neither theorem=SINGLE_LIMB_ADD_NEITHER carry=CF encoding=BooleanFlag lower=m upper=p
SINGLE_LIMB_STEP phase=main availability=both theorem=SINGLE_LIMB_ADD_BOTH carry=CF encoding=BooleanFlag lower=0 upper=MIN (m) (n)
SINGLE_LIMB_STEP phase=tail availability=second theorem=SINGLE_LIMB_ADD_SECOND carry=CF encoding=BooleanFlag lower=MIN (m) (n) upper=n
SINGLE_LIMB_STEP phase=pad availability=neither theorem=SINGLE_LIMB_ADD_NEITHER carry=CF encoding=BooleanFlag lower=n upper=p
```

This is the **instantiation data**, not a discharged body. The emitted answer
still refuses; the first undischarged obligation is `InductiveStep(main)`.

## 5. The precise obstruction

The partial candidate's answer (`attempt_3.answer`, SHA-256
`411ef9c9795837354768f3205b2ae757669117ebbd1fd35f5cbebbd01de826b7`):

```
W64_GEN_TAC `p:num` THEN ... BIGNUM_TERMRANGE_TAC `m:num` `a:num` THEN
ASM_CASES_TAC `m:num = 0` THENL
 [ ALL_TAC;
   ENSURES_WHILE_DOWN_TAC `m:num` `pc + 0x7c` `pc + 0x94`
     `\j t. read X1 t = z /\ read X3 t = x /\ read X5 t = y /\
            read X2 t = word(m - j) /\ ... /\
            &(bignum_from_memory(z,j) t):real =
            &(lowdigits a j) + &(lowdigits b j)
            - &2 pow (64 * j) * &(bitval(read CF t))` THEN
   ASM_REWRITE_TAC[] ]
```

Two facts make this not the decoded principal phase:

1. The induction bound is `m` (the `--count` symbol), while the decoded
   principal phase is the common prefix of length `MIN(m,n)`
   (`SINGLE_LIMB_STEP phase=main … upper=MIN (m) (n)`). The residual's
   `forall i. i < m …` step therefore quantifies over limbs the machine's
   principal loop does not walk.
2. Even with the bound corrected, the body needs the `ENSURES_*` decomposition
   for the six decoded instructions between `pc+0x7c` and `pc+0x94`: the
   `BIGNUM_FROM_MEMORY_STEP` rewrite, the `GHOST_INTRO_TAC` of the incoming
   carry, the six instruction semantics, the low/high-digit update, and the
   pointer-difference step. `tools/single_limb_check.ml` supplies the arithmetic
   lemma that step 3 uses (`SINGLE_LIMB_ADD_BOTH`), but the evaluator's setup
   is unchanged, so the theorem is not in the answer's environment; and the
   surrounding decomposition is not generated.

The named remaining obligation is therefore exactly:

```
InductiveStep(main)  — the `forall i` block of the captured residual below
```

## 6. The loop trajectory (real kernel, final tree)

```
$ TEKMERION_CAPTURE_CAP=8G TEKMERION_CAPTURE_TIMEOUT=900 \
    tools/cap.sh --timeout 3600 8G -- ./target/debug/residual_loop \
      --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm --source x --dest z \
      --count m --conjunct-names frame,highdigits,carry --enable frame \
      --out-dir .bench/xcii84/loop_add_final --max-iterations 3 --partial
LOOP_RESULT closed=false iterations=3 residual_driven=true trajectory=.bench/xcii84/loop_add_final/trajectory.md
cap.sh: group=3925144 rc=0 sampled_group_peak_rss_kb=715284 max_process_vmhwm_kb=658540
```

| attempt | enabled | residual NF | typed residual | outcome |
|---:|---|---:|---|---|
| 1 | `frame` | 2 | `specification … missing_precondition=bignum prefix` | Failed → enable `highdigits` |
| 2 | `frame,highdigits` | 2 | `conservation … deps=[(carry, Unaccounted)]` | Failed → enable `carry` |
| 3 | `frame,highdigits,carry` | 6 | `control-flow uncovered=[104,184,220] …` | Failed; residual below |

Channels: `t=1 r=2`; `t=2 r=2 d=0`; `t=3 r=6 d=4 s=4`.

Attempt 3's residual (verbatim from the trajectory; the first `forall i` block
is `InductiveStep(main)`):

```
2 subgoals (2 total)

  0 [`p < 2 EXP 64`]
  1 [`val (word p) = p`]
  2 [`z < 2 EXP 64`]
  3 [`val (word z) = z`]
  4 [`m < 2 EXP 64`]
  5 [`val (word m) = m`]
  6 [`x < 2 EXP 64`]
  7 [`val (word x) = x`]
  8 [`n < 2 EXP 64`]
  9 [`val (word n) = n`]
 10 [`y < 2 EXP 64`]
 11 [`val (word y) = y`]
 12 [`nonoverlapping_modulo (2 EXP 64) (pc,224) (z,8 * p)`]
 13 [`word x = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * m) (z,8 * p)`]
 14 [`word y = word z \/ nonoverlapping_modulo (2 EXP 64) (y,8 * n) (z,8 * p)`]
 15 [`a < 2 EXP (64 * m)`]
 16 [`~(m = 0)`]

`ensures arm
 (\s.
      aligned_bytes_loaded s (word pc) bignum_add_mc /\
      read PC s = word pc /\
      (read X0 s = word p /\
       read X1 s = word z /\
       read X2 s = word m /\
       read X3 s = word x /\
       read X4 s = word n /\
       read X5 s = word y) /\
      bignum_from_memory (word x,m) s = a /\
      bignum_from_memory (word y,n) s = b)
 (\s.
      aligned_bytes_loaded s (word pc) bignum_add_mc /\
      read PC s = word (pc + 124) /\
      read X1 s = z /\
      read X3 s = x /\
      read X5 s = y /\
      read X2 s = word (m - m) /\
      bignum_from_memory (word_add x (word (8 * m)),m - m) s = highdigits a m /\
      bignum_from_memory (word_add y (word (8 * m)),m - m) s = highdigits b m /\
      &(bignum_from_memory (z,m) s) =
      &(lowdigits a m) +
      &(lowdigits b m) - &2 pow (64 * m) * &(bitval (read CF s)))
 (MAYCHANGE [PC; X0; X2; X4; X6; X7; X8] ,,
  MAYCHANGE [NF; ZF; CF; VF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)]) /\
 (forall i.
      i < m /\ ~(i = m) /\ 0 < m
      ==> ensures arm
          (\s.
               aligned_bytes_loaded s (word pc) bignum_add_mc /\
               read PC s = word (pc + 124) /\
               read X1 s = z /\
               read X3 s = x /\
               read X5 s = y /\
               read X2 s = word (m - (i + 1)) /\
               bignum_from_memory
               (word_add x (word (8 * (i + 1))),m - (i + 1))
               s =
               highdigits a (i + 1) /\
               bignum_from_memory
               (word_add y (word (8 * (i + 1))),m - (i + 1))
               s =
               highdigits b (i + 1) /\
               &(bignum_from_memory (z,i + 1) s) =
               &(lowdigits a (i + 1)) +
               &(lowdigits b (i + 1)) -
               &2 pow (64 * (i + 1)) * &(bitval (read CF s)))
          (\s.
               aligned_bytes_loaded s (word pc) bignum_add_mc /\
               read PC s = word (pc + 148) /\
               read X1 s = z /\
               read X3 s = x /\
               read X5 s = y /\
               read X2 s = word (m - i) /\
               bignum_from_memory (word_add x (word (8 * i)),m - i) s =
               highdigits a i /\
               bignum_from_memory (word_add y (word (8 * i)),m - i) s =
               highdigits b i /\
               &(bignum_from_memory (z,i) s) =
               &(lowdigits a i) +
               &(lowdigits b i) - &2 pow (64 * i) * &(bitval (read CF s)))
          (MAYCHANGE [PC; X0; X2; X4; X6; X7; X8] ,,
           MAYCHANGE [NF; ZF; CF; VF] ,,
           MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum (word z,p)])) /\
 (forall i.
      0 < i /\ i < m /\ ~(i = m) /\ ~(i = 0) /\ 0 < m
      ==> ensures arm
          (\s.
               aligned_bytes_loaded s (word pc) bignum_add_mc /\
               read PC s = word (pc + 148) /\
               read X1 s = z /\
               read X3 s = x /\
               read X5 s = y /\
               read X2 s = word (m - i) /\
               bignum_from_memory (word_add x (word (8 * i)),m - i) s =
               highdigits a i /\
               bignum_from_memory (word_add y (word (8 * i)),m - i) s =
               highdigits b i /\
               &(bignum_from_memory (z,i) s) =
               &(lowdigits a i) +
               &(lowdigits b i) - &2 pow (64 * i) * &(bitval (read CF s)))
          (\s.
               aligned_bytes_loaded s (word pc) bignum_add_mc /\
               read PC s = word (pc + 124) /\
               read X1 s = z /\
               read X3 s = x /\
               read X5 s = y /\
               read X2 s = word (m - i) /\
               bignum_from_memory (word_add x (word (8 * i)),m - i) s =
               highdigits a i /\
               bignum_from_memory (word_add y (word (8 * i)),m - i) s =
               highdigits b i /\
               &(bignum_from_memory (z,i) s) =
               &(lowdigits a i) +
               &(lowdigits b i) - &2 pow (64 * i) * &(bitval (read CF s)))
          (MAYCHANGE [PC; X0; X2; X4; X6; X7; X8] ,,
           MAYCHANGE [NF; ZF; CF; VF] ,,
           MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum (word z,p)])) /\
 ensures arm
 (\s.
      aligned_bytes_loaded s (word pc) bignum_add_mc /\
      read PC s = word (pc + 148) /\
      read X1 s = z /\
      read X3 s = x /\
      read X5 s = y /\
      read X2 s = word (m - 0) /\
      bignum_from_memory (word_add x (word (8 * 0)),m - 0) s = highdigits a 0 /\
      bignum_from_memory (word_add y (word (8 * 0)),m - 0) s = highdigits b 0 /\
      &(bignum_from_memory (z,0) s) =
      &(lowdigits a 0) +
      &(lowdigits b 0) - &2 pow (64 * 0) * &(bitval (read CF s)))
 (\s.
      (read PC s = word (pc + 104) \/
       read PC s = word (pc + 184) \/
       read PC s = word (pc + 220)) /\
      bignum_from_memory (word z,p) s = (a + b) MOD 2 EXP (64 * p) /\
      2 EXP (64 * p) * val (read X0 s) + bignum_from_memory (word z,p) s =
      lowdigits a p + lowdigits b p)
 (MAYCHANGE [PC; X0; X2; X4; X6; X7; X8] ,,
  MAYCHANGE [NF; ZF; CF; VF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`

  0 [`p < 2 EXP 64`]
  ...
 16 [`m = 0`]

`ensures arm
 ... (zero-trip goal, identical exit postcondition) ...`
```

The second subgoal is the `m = 0` zero-trip branch (also unproved). No attempt
printed `===VERDICT===`; `closed=false`.

## 7. Provenance (four properties)

No complete add/sub answer exists, so the properties apply to the artifacts
produced (the Part-1 tool, the `CarryEncoding`, and the `SINGLE_LIMB_STEP`
records):

1. **Emitted by the compiler / derived from the plan:** the
   `SINGLE_LIMB_STEP` records are produced by `lower_arith_close` from the
   decoded `PhaseSum`s and operand names; the `CarryEncoding` is derived from
   the decoded form and register role. The Part-1 theorems are kernel lemmas
   written for this task, not compiled from a proof file.
2. **What was consulted:** §2. `derive::{default,x86}_semantics` (the same
   tables XCII.83 used), the s2n-bignum accumulator **library lemmas**, the
   word library, and the human proofs only for flag conventions. **No upstream
   proof body is emitted.**
3. **Transfer:** the Part-1 theorems are family- and architecture-generic
   (word-level, no operand names); `carry_encoding` is called from the tail,
   partial and phase-rule paths, so add/sub and both architectures share it.
4. **Foundational validity:** all 14 theorems were replayed in a real HOL Light
   session with `hyp=[]` and `check_axioms ()` passing (§1). The `arm.bignum_add`
   answer does not exist, so there is no answer replay; the residual loop was
   run on the real kernel (§6).

## 8. Non-regression

```
$ tools/cap.sh --timeout 3600 8G -- python3 .bench/xcii39/nonregress.py
accepted_rows=247
audit_entries_matching_rows=247
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=0
cap.sh: group=3922425 rc=1 sampled_group_peak_rss_kb=206008 max_process_vmhwm_kb=184712
```

The four mismatches are exactly the p25519 rows, each `got` = its recorded
previous answer:

| task | got = previous |
|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

The two `superseded` rows remain superseded and refuse by name:

```
arm.bignum_madd: REFUSED at close: … no structural close is registered …
x86.bignum_madd: REFUSED by structure: … returns at offset 0x8e but the postcondition names pc + 0x84
```

`EMIT_FAILED=0` among the 247 `official_accepted` rows.

## 9. Gates (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 \
    tools/cap.sh --timeout 3600 8G -- cargo test --offline
running 390 tests (lib) … test result: ok. 390 passed; 0 failed
all integration suites ok; Doc-tests: 4 passed, 1 ignored
cap.sh: group=3913499 rc=0 sampled_group_peak_rss_kb=2003560 max_process_vmhwm_kb=1262848

$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … rc=0
cap.sh: group=3912607 rc=0 sampled_group_peak_rss_kb=1408752 max_process_vmhwm_kb=729808

$ tools/cap.sh --timeout 600 8G -- bash tests/ix89/structure_routing_contract.sh \
    --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
    --shape-src src/tools/shape.rs --binary target/debug/emit --require-count 6
ROUTE_CONTRACT_OK
cap.sh: group=3913382 rc=0 sampled_group_peak_rss_kb=15684 max_process_vmhwm_kb=5928
```

## 10. Cap used

`C = 8 G = min(12 G, floor(24/3) G)` from the 24 GB available at the start.
Every inline, native compile, link, kernel run, loop attempt, test, clippy,
contract and sweep ran through `tools/cap.sh`, one at a time; the capture child
honoured `TEKMERION_CAPTURE_CAP=8G`. Cap lines are quoted per run. At
receipt-writing time `free -g` reports 13 GB available; no further heavy run
was made under the earlier cap.

## 11. Files, scope, commit

- Added: `tools/single_limb_check.ml`; this receipt.
- Changed: `src/tools/proof_ir.rs` (`CarryEncoding`, `carry_encoding`,
  `CarryEncoding::to_hol_in`, `TailStep::conservation` takes the encoding, the
  `carry_encoding_…` test); `src/tools/emit.rs` (the tail call passes the
  encoding, the partial renderer is form- and encoding-aware, and
  `SINGLE_LIMB_STEP` is emitted per phase); `TODO.md` (T8.1.5 and T8.2.1
  marked, T8.2.2 obstruction recorded).
- Not changed: task statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii84/**` is git-ignored; no `.o` committed,
  nothing under `.bench/` committed.
- Commit on `staging`: `XCII.84:`.

## 12. Next target

Generate the principal `ENSURES_*` body from the decoded `LoopPhase`
(`head_step .. tail_step`), using the corrected bound `MIN(m,n)` (the
`SINGLE_LIMB_STEP` upper) and the Part-1 theorem for the ADCS step; the missing
pieces are the clamp-preamble discharge, the `n <= m` case split, the six-step
`ARM_STEPS_TAC`-equivalent simulation, the memory-prefix rewrite, the pointer
difference, and the three-exit disjunction. Then the tail/pad phases reuse
`SINGLE_LIMB_{ADD,SUB}_FIRST/SECOND/NEITHER` without a specialised body.
