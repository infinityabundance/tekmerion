(* ========================================================================= *)
(* tools/carry_mask_check.ml                                                 *)
(*                                                                           *)
(* XCII.477.  The carry-mask algebra of the x86 materialisation `SBB r,r`    *)
(* used in the `bignum_cmadd` principal loop.  Supports T11.87.6.            *)
(*                                                                           *)
(* In the principal phase the loop does                                       *)
(*                                                                           *)
(*     adc   r11, [z+i]        ; r11 <- r11 + z[i] + CF                       *)
(*     sbb   rbx, rbx          ; rbx <- rbx - rbx - CF = -CF                  *)
(*     ...                                                                    *)
(*     sub   rdx, rbx          ; rdx <- rdx - (-CF) = rdx + CF  (mod 2^64)    *)
(*                                                                           *)
(* So `SBB r,r` materialises the carry `c` as the machine word                *)
(* `m = (B - 1) * c` with `B = 2^64` (the all-ones mask for `c = 1`, zero     *)
(* for `c = 0`), and the following `sub` wraps modulo `B`.  For a word `d`,    *)
(* the machine therefore computes the word value `(d - m) MOD B`, which is    *)
(* congruent to `d + c` because `m = (B-1)*c == -c (mod B)`.                  *)
(*                                                                           *)
(* IMPORTANT -- truncation vs. wrapping.  The natural-number reading         *)
(* `(d - (B-1)*c) MOD B = (d+c) MOD B` is FALSE in HOL because `-` on `:num`  *)
(* truncates at zero: with B = 2, d = 0, c = 1 the left side is             *)
(* `(0 - 1) MOD 2 = 0` while the right side is `(0 + 1) MOD 2 = 1`.  The      *)
(* machine subtraction wraps, and its value is exactly                       *)
(*                                                                           *)
(*     (d + B - (B - 1) * c) MOD B                                           *)
(*                                                                           *)
(* (well defined since `(B-1)*c <= B-1 < B <= d + B`, so no truncation), and  *)
(* that is the identity CARRY_MASK_VALUE proves below.  This is not a         *)
(* weakening: it is the correct value of the machine `word_sub`, as the       *)
(* word-level CARRY_MASK_WORD confirms.  The requested truncated form is      *)
(* recovered exactly in the no-borrow case (see the note in the receipt).     *)
(*                                                                           *)
(* The flagged subtlety -- the reconstructed addition carry `q` and the       *)
(* machine-subtraction borrow `beta` satisfy `q = c - beta`, NOT the          *)
(* unconditional complement `q = 1 - beta` -- is CARRY_MASK_BORROW, proved    *)
(* exactly as stated.                                                         *)
(*                                                                           *)
(* This script is self-contained: it loads only the standard HOL Light word   *)
(* library `Library/words.ml` (as tools/montredc_check.ml does) and nothing    *)
(* from the project tree.  Run:                                              *)
(*                                                                           *)
(*   cat tools/carry_mask_check.ml | .bench/hol-light-stamp3/hol.sh          *)
(* Every theorem prints its stamped axiom mask via `stamp_of`.  The permitted *)
(* axioms are 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX; empty hypotheses    *)
(* with mask [1;2;3] is a foundational kernel check.                         *)
(* ========================================================================= *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* 1. CARRY_MASK_VALUE: the value of the machine subtraction `d - m`, modulo *)
(*    B, is the value of `d + c`, modulo B.  Stated in the wrapped form that *)
(*    is the actual word value (no truncation at zero).                      *)
(* ------------------------------------------------------------------------- *)

let CARRY_MASK_VALUE = prove
 (`!B d c. 2 <= B /\ c <= 1 /\ d < B ==>
     (d + B - (B - 1) * c) MOD B = (d + c) MOD B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `c = 0` THENL
   [ ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
     MATCH_MP_TAC MOD_EQ THEN EXISTS_TAC `1` THEN
     REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `c = 1` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
  MATCH_MP_TAC MOD_EQ THEN EXISTS_TAC `0` THEN
  REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ASM_ARITH_TAC);;
Printf.printf "CARRY_MASK_VALUE axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of CARRY_MASK_VALUE)));;

(* ------------------------------------------------------------------------- *)
(* 2. CARRY_MASK_BORROW: the reconstructed addition carry `q` and the machine *)
(*    subtraction borrow `beta` satisfy `q = c - beta` (for `c in {0,1}`).    *)
(*    The left side is `q`; the right side is `c` minus `beta`.               *)
(* ------------------------------------------------------------------------- *)

let CARRY_MASK_BORROW = prove
 (`!B d c. 2 <= B /\ c <= 1 /\ d < B ==>
     (if B <= d + c then 1 else 0) =
     c - (if d < (B - 1) * c then 1 else 0)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `c = 0` THENL
   [ ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
     SUBGOAL_THEN `~(d < 0)` ASSUME_TAC THENL [ ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `~(B <= d)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `c = 1` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_CASES_TAC `d < B - 1` THENL
   [ SUBGOAL_THEN `~(B <= d + 1)` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN ARITH_TAC ;
     SUBGOAL_THEN `B <= d + 1` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN ARITH_TAC ]);;
Printf.printf "CARRY_MASK_BORROW axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of CARRY_MASK_BORROW)));;

(* ------------------------------------------------------------------------- *)
(* 3. CARRY_MASK_WORD: over `:64 word`, subtracting the materialised carry    *)
(*    `word_sub (word 0) (word c)` from any word `d` equals adding `word c`.  *)
(*    This is the word-level identity the x86 `sbb`/`sub` pair realises.       *)
(* ------------------------------------------------------------------------- *)

let CARRY_MASK_WORD = prove
 (`!c:num d:64 word. c <= 1 ==>
     word_sub d (word_sub (word 0:64 word) (word c:64 word)) =
     word_add d (word c)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN CONV_TAC WORD_RULE);;
Printf.printf "CARRY_MASK_WORD axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of CARRY_MASK_WORD)));;

(* ------------------------------------------------------------------------- *)
(* 4. CARRY_MASK_64: the `B = 2^64` instantiation of CARRY_MASK_VALUE, i.e.  *)
(*    the width of the x86 general-purpose registers.                        *)
(* ------------------------------------------------------------------------- *)

let CARRY_MASK_64 = prove
 (`!d c. c <= 1 /\ d < 2 EXP 64 ==>
     (d + 2 EXP 64 - (2 EXP 64 - 1) * c) MOD (2 EXP 64) =
     (d + c) MOD (2 EXP 64)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC CARRY_MASK_VALUE THEN
  ASM_REWRITE_TAC[] THEN
  CONV_TAC NUM_REDUCE_CONV);;
Printf.printf "CARRY_MASK_64 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of CARRY_MASK_64)));;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with an empty hypothesis list.            *)
(* ------------------------------------------------------------------------- *)

List.iter
  (fun (name, th) ->
     if hyp th <> [] then
       failwith ("carry_mask_check: " ^ name ^ " retained hypotheses"))
  [("CARRY_MASK_VALUE", CARRY_MASK_VALUE);
   ("CARRY_MASK_BORROW", CARRY_MASK_BORROW);
   ("CARRY_MASK_WORD", CARRY_MASK_WORD);
   ("CARRY_MASK_64", CARRY_MASK_64)];;
Printf.printf "===CARRY_MASK_OK===\n%!";;
