(* tools/bridge_signed.ml — the signed, mixed-width arithmetic step.
 *
 * The schoolbook column-sum engine (tools/bridge_mul.ml) is an unsigned
 * additive convolution over 64x64 partial products.  The ARM `fastmul`
 * Karatsuba objects are outside it for three reasons, proved here as reusable
 * kernel-checked facts (0 hypotheses, no new axioms):
 *
 *  (1) their diagonal squares are built from three 32x32 `umull`s with a
 *      `lsl #33` accumulate and an `lsr #31` carry, not one 64x64 product;
 *  (2) their middle term is a *subtracted* difference carried through
 *      `SUBS/SBCS/CSETM/EOR/...`, i.e. a borrow chain, so the limbs are
 *      signed intermediate values even though the machine words are unsigned;
 *  (3) they recombine by the Karatsuba identity
 *          (l + B*h)^2 = B^2*h^2 + l^2 + B*(h^2 + l^2 - (l-h)^2)
 *      rather than the schoolbook convolution.
 *
 * The lemmas below are the mathematical content of those three steps.  They
 * are stated in the exact vocabulary the decoded slices use (`word`,
 * `word_zx`, `word_ushr`, `2 EXP`, `bitval`) so the emitter can substitute
 * them into a simulated-state proof without a per-task script.
 * Kept in its own file (bridge_mul/bridge_half precedent) so tools/bridge.ml
 * stays byte-identical.  See research/receipts/xcii12-karatsuba-signed.md.
 *)

(* ------------------------------------------------------------------------- *)
(* (1) Mixed-width lift: the exact 32x32 `umull`.                            *)
(*     `umull wd, wn, wm` produces `word(0 + val wn * val wm)` in a 64-bit    *)
(*     register; its value is the full 32x32 product (no truncation), because *)
(*     the product of two < 2^32 values is < 2^64.  This is the widening     *)
(*     analogue of MUL_PARTIAL_LIFT's 64x64 `mul` low half.                   *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_UMULL32_LIFT = prove
 (`!x y. val(word(0 + val(x:int32) * val(y:int32)):int64) = val x * val y`,
  REPEAT GEN_TAC THEN REWRITE_TAC[ADD_CLAUSES; VAL_WORD_EQ_EQ] THEN
  REWRITE_TAC[DIMINDEX_64; ARITH_RULE `2 EXP 64 = 2 EXP 32 * 2 EXP 32`] THEN
  MATCH_MP_TAC LT_MULT2 THEN
  REWRITE_TAC[GSYM DIMINDEX_32; VAL_BOUND]);;

(* ------------------------------------------------------------------------- *)
(* (1b) The `lsl #33` accumulate law.  The diagonal construction shifts the  *)
(*      cross half-product left by 33 and keeps the low 64 bits, then        *)
(*      recovers the carry as the bits above 31.                             *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_SHL33_MOD = prove
 (`!n. (2 EXP 33 * n) MOD 2 EXP 64 = 2 EXP 33 * n MOD 2 EXP 31`,
  REWRITE_TAC[GSYM MOD_MULT2] THEN ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* (1c) Splitting a 64-bit word into its two 32-bit halves.                   *)
(*      `val x = 2^32 * val(high half) + val(low half)`.  This is what turns  *)
(*      the three 32x32 products back into the 64-bit operand the diagonal   *)
(*      square is about.                                                     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_WORD_SPLIT32 = prove
 (`!x. 2 EXP 32 * val(word_zx(word_ushr x 32):int32) + val(word_zx x:int32) =
       val(x:int64)`,
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_ZX_GEN; DIMINDEX_32] THEN
  GEN_TAC THEN REWRITE_TAC[GSYM MOD_MULT_MOD; GSYM EXP_ADD] THEN
  CONV_TAC(ONCE_DEPTH_CONV NUM_ADD_CONV) THEN
  MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[VAL_BOUND_64]);;

(* ------------------------------------------------------------------------- *)
(* (1d) The diagonal recombination: the three 32x32 products (low^2,          *)
(*      low*high shifted by 33, high^2 shifted by 64) sum to the 64-bit        *)
(*      square.  Stated over reals so the caller can feed it straight to      *)
(*      REAL_RING/REAL_ARITH after the numeric split of BRIDGE_WORD_SPLIT32.  *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_SQR2_DIAGONAL = REAL_RING
 (`!(lo:real) (hi:real).
     (lo + &2 pow 32 * hi) pow 2 =
      lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`);;

(* The same fact in the machine's own vocabulary: the 64-bit value of the
 * split word squares to the three lifted 32-bit products. *)
let BRIDGE_SQR2_SPLIT = prove
 (`!(x:int64) (lo:real) (hi:real).
     &(val x) = lo + &2 pow 32 * hi
     ==> &(val x) * &(val x) =
         lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`,
  REPEAT GEN_TAC THEN DISCH_THEN SUBST1_TAC THEN
  MATCH_ACCEPT_TAC
   (REAL_RING
     `(lo + &2 pow 32 * hi) * (lo + &2 pow 32 * hi) =
      lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`));;

(* ------------------------------------------------------------------------- *)
(* (2) Signed/borrow telescoping.                                            *)
(*     A borrow-carrying subtraction produces words whose (unsigned) value D  *)
(*     represents x - y plus a `2^W` borrow term.  Subtracting the borrow     *)
(*     term recovers the exact integer difference x - y, which may be         *)
(*     negative; the machine keeps the borrow in a flag so the words stay     *)
(*     unsigned.  This is the local step; composing it over the limb chain    *)
(*     telescopes the borrows into the single final flag used below.          *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_BORROW_TELESCOPE = prove
 (`!W (X:real) (Y:real) (D:real) (b:bool).
     (if b then X + &2 pow W = Y + D else X = Y + D)
     ==> D - &2 pow W * &(bitval b) = X - Y`,
  REPEAT GEN_TAC THEN
  ASM_CASES_TAC `b:bool` THEN ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
  REAL_ARITH_TAC);;

(* The magnitude the sign-magnitude correction produces in the borrowed case:
 * when x < y the words d and the borrow flag are turned into 2^W - d, which
 * is the positive difference y - x.  Stated over naturals with the borrow
 * equation, so it composes with BRIDGE_BORROW_TELESCOPE. *)
let BRIDGE_BORROW_MAGNITUDE = prove
 (`!W (x:real) (y:real) (d:real).
     x < y /\ x + &2 pow W = y + d
     ==> &2 pow W - d = y - x`,
  REPEAT GEN_TAC THEN REAL_ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* (3) Karatsuba recombination.                                              *)
(*     The identity the decoded slice computes: with B = 2^(64 * limbs/2),    *)
(*     (l + B*h)^2 = B^2*h^2 + l^2 + B*(h^2 + l^2 - (l-h)^2).                 *)
(*     The middle bracket is (l+h)^2 - l^2 - h^2 = 2lh, but the object        *)
(*     evaluates it as h^2+l^2-(l-h)^2 with the squared difference subtracted *)
(*     (see the decoded slice: the middle square is subtracted, not added).   *)
(*     `B` is left general; the caller instantiates it at 2^(64*limbs/2).     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_KARATSUBA_RECOMBINE = REAL_RING
 (`!(l:real) (h:real) (B:real).
     (l + B * h) pow 2 =
      B pow 2 * h pow 2 + l pow 2 + B * (h pow 2 + l pow 2 - (l - h) pow 2)`);;

(* The same identity with B a power of two, which is how the object's
 * `2^128`/`2^256` split instantiates it. *)
let BRIDGE_KARATSUBA_RECOMBINE_POW2 = REAL_RING
 (`!(l:real) (h:real) k.
     (l + &2 pow k * h) pow 2 =
      (&2 pow k) pow 2 * h pow 2 + l pow 2 +
      &2 pow k * (h pow 2 + l pow 2 - (l - h) pow 2)`);;
