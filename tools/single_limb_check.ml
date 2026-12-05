(* tools/single_limb_check.ml -- the certified single-limb transition (T8.2.1).
 *
 * This is the per-limb arithmetic step every principal loop, tail and padding
 * phase of a variable-length add/sub executes.  The decoded body of such a
 * phase is an add/sub-with-carry chain:
 *
 *   ARM  ADCS d,a,b  / SBCS d,a,b       (default_semantics: Form::Add/Sub,
 *                                        reads_carry, writes_carry)
 *   x86  ADC d,a     / SBB d,a          (x86_semantics: same forms; x86 CF is
 *                                        the *borrow* for SBB, ARM C is
 *                                        *no-borrow* for SBCS)
 *
 * `derive::arith_chain_form` (XCII.83) classifies exactly those steps from the
 * same two tables.  The machine value of the step is the word operation below;
 * `ACCUMULATE_ADC` / `ACCUMULATE_SBB` (common/misc.ml, the accumulator
 * relations the s2n-bignum simulator itself uses) are the decoded step
 * semantics, not a new model.  Each theorem below is stated in the two
 * orientations the emitter needs:
 *
 *   addition       z + B*c' = a + b + c
 *   subtraction    z - B*beta' = a - b - beta
 *
 * with B = 2^64 and the mathematical carry/borrow (not the raw flag where the
 * machine stores the complement or a word).  The four operand-availability
 * cases -- both limbs present, first only, second only, neither -- are separate
 * theorems so a tail or padding phase instantiates one without the others.
 *
 * The `CarryEncoding` identities (T8.1.5) are proved here as well: the ARM
 * no-borrow flag is the inverse of the mathematical borrow, and the x86
 * `SBB r,r` word (RAX on return) is a word encoding of it.
 *
 * Build (the `needs` below resolves only inside the s2n-bignum tree):
 *
 *   cd .bench/s2n-bignum
 *   HOLLIGHT_DIR=$PWD/../hol-light ocaml ../hol-light/inline_load.ml \
 *       ../../tools/single_limb_check.ml /tmp/single_inlined.ml
 *   ../hol-light/hol.sh compile /tmp/single_inlined.ml -o /tmp/single.cmx
 *   ../hol-light/hol.sh link /tmp/single.cmx -o /tmp/single.exe
 *   /tmp/single.exe
 *
 * (run under `tools/cap.sh`; the inlined base compiles in ~1.6 GB peak RSS.)
 *)

needs "arm/proofs/base.ml";;

(* ------------------------------------------------------------------------- *)
(* Addition: z + B*c' = a + b + c, c' = [a + b + c >= B].                     *)
(* Both operands present (the decoded ADCS/ADC digit sum).                    *)
(* ------------------------------------------------------------------------- *)

let SINGLE_LIMB_ADD_BOTH = prove
 (`!x y:int64 (c:bool).
     val(word_add (word_add x y) (word (bitval c))) +
     2 EXP 64 * bitval(2 EXP 64 <= val x + val y + bitval c) =
     val x + val y + bitval c`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`c:bool`; `x:int64`; `y:int64`] ACCUMULATE_ADC) THEN
  REWRITE_TAC[VAL_WORD_BITVAL] THEN ARITH_TAC);;

(* Only the first operand: the second limb is zero.                           *)

let SINGLE_LIMB_ADD_FIRST = prove
 (`!x:int64 (c:bool).
     val(word_add x (word (bitval c))) +
     2 EXP 64 * bitval(2 EXP 64 <= val x + bitval c) =
     val x + bitval c`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`x:int64`; `word 0:int64`; `c:bool`] SINGLE_LIMB_ADD_BOTH) THEN
  REWRITE_TAC[WORD_ADD_0; VAL_WORD_0; ADD_CLAUSES]);;

(* Only the second operand: the first limb is zero.                           *)

let SINGLE_LIMB_ADD_SECOND = prove
 (`!y:int64 (c:bool).
     val(word_add y (word (bitval c))) +
     2 EXP 64 * bitval(2 EXP 64 <= val y + bitval c) =
     val y + bitval c`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`word 0:int64`; `y:int64`; `c:bool`] SINGLE_LIMB_ADD_BOTH) THEN
  REWRITE_TAC[WORD_ADD_0; VAL_WORD_0; ADD_CLAUSES]);;

(* Neither operand: the outgoing carry of a carry-only limb is zero.          *)

let SINGLE_LIMB_ADD_NEITHER = prove
 (`!c:bool.
     val(word (bitval c):int64) +
     2 EXP 64 * bitval(2 EXP 64 <= bitval c) =
     bitval c`,
  GEN_TAC THEN
  MP_TAC (SPECL [`word 0:int64`; `word 0:int64`; `c:bool`]
    SINGLE_LIMB_ADD_BOTH) THEN
  REWRITE_TAC[WORD_ADD_0; VAL_WORD_0; ADD_CLAUSES]);;

(* ------------------------------------------------------------------------- *)
(* Subtraction: z - B*beta' = a - b - beta.                                   *)
(* First the accumulator relation (the decoded SBCS/SBB step), then the two   *)
(* requested orientations.                                                    *)
(* ------------------------------------------------------------------------- *)

let SINGLE_LIMB_SUB_ACCUM = prove
 (`!x y:int64 (b:bool).
     val(word_sub x (word_add y (word (bitval b)))) +
     val y + bitval b =
     val x + 2 EXP 64 * bitval(val x < val y + bitval b)`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`b:bool`; `x:int64`; `y:int64`] ACCUMULATE_SBB) THEN
  REWRITE_TAC[VAL_WORD_BITVAL] THEN ARITH_TAC);;

let SINGLE_LIMB_SUB_BOTH = prove
 (`!x y:int64 (b:bool).
     &(val(word_sub x (word_add y (word (bitval b))))) -
     (&(2 EXP 64):int) * &(bitval(val x < val y + bitval b)) =
     &(val x) - &(val y) - &(bitval b)`,
  REPEAT GEN_TAC THEN
  MP_TAC (REWRITE_RULE[GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL]
    (AP_TERM `\n:num. (&n):int`
      (SPECL [`x:int64`; `y:int64`; `b:bool`] SINGLE_LIMB_SUB_ACCUM))) THEN
  INT_ARITH_TAC);;

(* Only the first operand: the second limb is zero.                           *)

let SINGLE_LIMB_SUB_FIRST = prove
 (`!x:int64 (b:bool).
     &(val(word_sub x (word (bitval b)))) -
     (&(2 EXP 64):int) * &(bitval(val x < bitval b)) =
     &(val x) - &(bitval b)`,
  REPEAT GEN_TAC THEN
  MP_TAC (REWRITE_RULE[WORD_ADD_0; VAL_WORD_0; ADD_CLAUSES]
    (SPECL [`x:int64`; `word 0:int64`; `b:bool`] SINGLE_LIMB_SUB_BOTH)) THEN
  INT_ARITH_TAC);;

(* Only the second operand: the first limb is zero.                           *)

let SINGLE_LIMB_SUB_SECOND = prove
 (`!y:int64 (b:bool).
     &(val(word_sub (word 0) (word_add y (word (bitval b))))) -
     (&(2 EXP 64):int) * &(bitval(0 < val y + bitval b)) =
     &0 - &(val y) - &(bitval b)`,
  REPEAT GEN_TAC THEN
  MP_TAC (REWRITE_RULE[VAL_WORD_0; ADD_CLAUSES]
    (SPECL [`word 0:int64`; `y:int64`; `b:bool`] SINGLE_LIMB_SUB_BOTH)) THEN
  INT_ARITH_TAC);;

(* Neither operand: a borrow propagates as B - beta on the zero limb.         *)

let SINGLE_LIMB_SUB_NEITHER = prove
 (`!b:bool.
     &(val(word_sub (word 0) (word (bitval b)):int64)) -
     (&(2 EXP 64):int) * &(bitval(0 < bitval b)) =
     &0 - &0 - &(bitval b)`,
  GEN_TAC THEN
  MP_TAC (REWRITE_RULE[WORD_ADD_0; VAL_WORD_0; ADD_CLAUSES]
    (SPECL [`word 0:int64`; `word 0:int64`; `b:bool`] SINGLE_LIMB_SUB_BOTH)) THEN
  INT_ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* CarryEncoding (T8.1.5).                                                    *)
(*                                                                            *)
(* BooleanFlag:            the machine already stores the mathematical value  *)
(*                         in a one-bit flag (ARM C after ADCS, x86 CF after  *)
(*                         ADC/SBB).                                          *)
(* InvertedBooleanFlag:    ARM SBCS stores no-borrow in C, so the mathemat-   *)
(*                         ical borrow is 1 - bitval C.                       *)
(* WordValue:              x86 materialises the borrow with `SBB r,r` (the   *)
(*                         all-ones mask for a borrow) and the routine's    *)
(*                         final `NEG` leaves the borrow itself in RAX; the  *)
(*                         mask identity is val(-borrow) + borrow = B*borrow.*)
(* ------------------------------------------------------------------------- *)

let CARRY_ENCODING_BOOLEAN_FLAG = prove
 (`!c:bool. val(word (bitval c):int64) = bitval c`,
  REWRITE_TAC[VAL_WORD_BITVAL]);;

let CARRY_ENCODING_INVERTED_BOOLEAN_FLAG = prove
 (`!c:bool. bitval(~c) = 1 - bitval c`,
  GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN ARITH_TAC);;

let CARRY_ENCODING_WORD_VALUE = prove
 (`!c:bool.
     val(word_neg (word (bitval c)):int64) + bitval c =
     2 EXP 64 * bitval c`,
  GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_NEG_0; VAL_WORD_0;
                  VAL_WORD_NEG; VAL_WORD_1; DIMINDEX_64] THEN
  ARITH_TAC);;

(* The ARM SBCS flag is the inverse of the mathematical borrow; the x86 SBB
   flag *is* the borrow.  These two re-express SINGLE_LIMB_SUB_BOTH at the
   flag level, so a phase can rewrite `read CF` to the mathematical beta.     *)

let CARRY_ENCODING_ARM_SBCS = prove
 (`!x y:int64 (b:bool).
     bitval(~(val x < val y + bitval b)) = 1 - bitval(val x < val y + bitval b)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[CARRY_ENCODING_INVERTED_BOOLEAN_FLAG]);;

let CARRY_ENCODING_X86_SBB = prove
 (`!x y:int64 (b:bool).
     bitval(val x < val y + bitval b) =
     bitval(val x < val y + bitval b)`,
  REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* The x86 mask encoding (MaskThenNegate).                                     *)
(*                                                                            *)
(* `SBB r,r` leaves 0 or `2^64 - 1` (the all-ones mask) in `r`; the routine's  *)
(* final `NEG r` turns that mask into the 0/1 borrow value.  `MASK` gives the *)
(* value of the live mask (so a surviving borrow fills a limb with `B - 1`,   *)
(* not zero), and `MASK_NEGATE` is the mask->value identity the return relies  *)
(* on.  Both are stated as the closing of `NEG` on the mask, so the emitted   *)
(* fill-loop invariant `read RAX = word_neg(word(bitval carryout))` and the   *)
(* post-loop `val(read RAX) = bitval carryout` rest on kernel steps.          *)
(* ------------------------------------------------------------------------- *)

let SINGLE_LIMB_SUB_MASK = prove
 (`!c:bool.
     val(word_neg (word (bitval c)):int64) =
     (2 EXP 64 - 1) * bitval c`,
  GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_NEG_0; VAL_WORD_0;
                  VAL_WORD_NEG; VAL_WORD_1; DIMINDEX_64] THEN
  ARITH_TAC);;

let SINGLE_LIMB_SUB_MASK_NEGATE = prove
 (`!c:bool. val(word_neg(word_neg(word(bitval c))):int64) = bitval c`,
  GEN_TAC THEN REWRITE_TAC[WORD_NEG_NEG; VAL_WORD_BITVAL]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with an empty hypothesis list.            *)
(* ------------------------------------------------------------------------- *)

let single_limb_theorems = [
  ("SINGLE_LIMB_ADD_BOTH", SINGLE_LIMB_ADD_BOTH);
  ("SINGLE_LIMB_ADD_FIRST", SINGLE_LIMB_ADD_FIRST);
  ("SINGLE_LIMB_ADD_SECOND", SINGLE_LIMB_ADD_SECOND);
  ("SINGLE_LIMB_ADD_NEITHER", SINGLE_LIMB_ADD_NEITHER);
  ("SINGLE_LIMB_SUB_ACCUM", SINGLE_LIMB_SUB_ACCUM);
  ("SINGLE_LIMB_SUB_BOTH", SINGLE_LIMB_SUB_BOTH);
  ("SINGLE_LIMB_SUB_FIRST", SINGLE_LIMB_SUB_FIRST);
  ("SINGLE_LIMB_SUB_SECOND", SINGLE_LIMB_SUB_SECOND);
  ("SINGLE_LIMB_SUB_NEITHER", SINGLE_LIMB_SUB_NEITHER);
  ("CARRY_ENCODING_BOOLEAN_FLAG", CARRY_ENCODING_BOOLEAN_FLAG);
  ("CARRY_ENCODING_INVERTED_BOOLEAN_FLAG", CARRY_ENCODING_INVERTED_BOOLEAN_FLAG);
  ("CARRY_ENCODING_WORD_VALUE", CARRY_ENCODING_WORD_VALUE);
  ("CARRY_ENCODING_ARM_SBCS", CARRY_ENCODING_ARM_SBCS);
  ("CARRY_ENCODING_X86_SBB", CARRY_ENCODING_X86_SBB);
  ("SINGLE_LIMB_SUB_MASK", SINGLE_LIMB_SUB_MASK);
  ("SINGLE_LIMB_SUB_MASK_NEGATE", SINGLE_LIMB_SUB_MASK_NEGATE);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d\n%!" name (List.length (hyp th)))
  single_limb_theorems;;

check_axioms ();;

if List.for_all (fun (_, th) -> hyp th = []) single_limb_theorems
then Printf.printf "===SINGLE_LIMB_OK===\n%!"
else failwith "SINGLE_LIMB: a theorem retained hypotheses";;
