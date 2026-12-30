(* ========================================================================= *)
(* bridge.ml -- generic bridge lemmas from a num/MOD (or int/rem, real/&)    *)
(* specification to a word-level circuit statement that certified SAT can    *)
(* discharge.                                                                *)
(*                                                                           *)
(* Parameterisation: the modulus `p` is an argument of every lemma, the limb *)
(* width (64) enters only through the numerals that appear in the shifts,    *)
(* and the number of limbs enters only through the nesting depth of the      *)
(* joins.  There is no P-256 constant, no P-256 limb list and no transposed  *)
(* human tactic fragment in this file: the arithmetic below is the general   *)
(* statement that `(m + n) MOD p`, `(&m - &n) rem &p` and `(p - n) MOD p`    *)
(* are what the machine's written residue is, for any `p`.                   *)
(*                                                                           *)
(* Provenance of the mathematics used:                                       *)
(*   MOD_ADD_CASES / MOD_LT / MOD_REFL / EXP_ADD / LT_MULT_LCANCEL  (arith)  *)
(*   INT_REM_UNIQ / INT_OF_NUM_* / INT_POW_ADD / INT_*_DISTRIB      (int)    *)
(*   VAL_WORD_JOIN_SIMPLE / VAL_WORD_0 / VAL_BOUND / VAL_WORD_BITVAL (words) *)
(*   MOD_UNIQ / SUB_ADD / VAL_WORD_ADD / VAL_WORD_SUB               (arith)  *)
(*                                                                           *)
(* The reference route: `ref_add' is the modular specification in one word    *)
(* operation, and ADD_REF_VAL is the only lemma that carries MOD.  SAT       *)
(* instances built on it are pure word statements.                          *)
(*                                                                           *)
(* Conversion note: INT_SHIFT_TO_JOIN_CONV accepts a *numeral* operand, not   *)
(* only `&(val x)' and `&(bitval b)'.  The case split substitutes a carry    *)
(* by the literal 0 or 1, so `&2 pow 64 * &0' must still become a join; if   *)
(* it does not, the accumulator equation is left as an opaque int atom and   *)
(* the flag it constrains is free.                                          *)
(*                                                                           *)
(* Kernel trust: every SAT refutation is replayed by the LCF kernel inside   *)
(* CSAT_REFUTE (csat_lib.ml); no solver certificate is trusted and no         *)
(* compiler enters the trusted base.                                         *)
(*                                                                           *)
(* DEVELOPMENT_ONLY (not lemmas; recorded so they cannot hide):             *)
(*   BRIDGE_ADD_TAC / BRIDGE_SUB_TAC / BRIDGE_NEG_TAC are *shape dispatch*.  *)
(*   They inspect the postcondition shape (sum MOD p, difference rem p,      *)
(*   complement MOD p), split at the single conditional that shape admits,   *)
(*   and call the generic lemmas above.  The old human tail (DECARRY_RULE,   *)
(*   DESUM_RULE, BOUNDER_TAC, EQUAL_FROM_CONGRUENT_MOD_MOD,                 *)
(*   REAL_INTEGER_TAC) is not used anywhere in this file.                    *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* 1. The modular specification, split at its single conditional correction. *)
(*                                                                           *)
(* Each lemma states the spec side in terms of the value the machine writes, *)
(* so the machine-side obligation that reaches SAT is a pure *sum* identity: *)
(* no MOD, no rem, no subtraction.                                           *)
(* ------------------------------------------------------------------------- *)

(* add: (m + n) MOD p, at most one correction because m < p and n < p. *)
let ADD_MOD_LT = prove
 (`!p m n. m < p /\ n < p /\ m + n < p ==> (m + n) MOD p = m + n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(m + n) MOD p = (if m + n < p then m + n else (m + n) - p)`
    (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_ADD_CASES THEN ASM_REWRITE_TAC[];
    ASM_REWRITE_TAC[]]);;

let ADD_MOD_GE = prove
 (`!p m n. m < p /\ n < p /\ p <= m + n ==> (m + n) MOD p = (m + n) - p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(m + n) MOD p = (if m + n < p then m + n else (m + n) - p)`
    (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_ADD_CASES THEN ASM_REWRITE_TAC[];
    SUBGOAL_THEN `~(m + n < p)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
    ASM_REWRITE_TAC[]]);;

(* `t = (m + n) - p' in sum form, so that the residue has no subtraction *)
let ADD_GE_SUM = prove
 (`!p m n t. p <= m + n ==> ((t = (m + n) - p) <=> (t + p = m + n))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC(ISPECL [`m + n:num`; `p:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `((m + n) - p) + p = m + n` THEN
    ASM_ARITH_TAC]);;

(* the same bridge, stated once in the shape a caller applies *)
let ADD_MOD_SPLIT = prove
 (`!p m n s t.
       0 < p /\ m < p /\ n < p /\
       (m + n < p ==> s = m + n) /\
       (p <= m + n ==> t + p = m + n)
       ==> (m + n) MOD p = (if m + n < p then s else t)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `m + n < p` THENL
   [ASM_SIMP_TAC[ADD_MOD_LT] THEN ASM_ARITH_TAC;
    SUBGOAL_THEN `p <= m + n` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
    ASM_SIMP_TAC[ADD_MOD_GE] THEN CONV_TAC SYM_CONV THEN
    ASM_SIMP_TAC[ADD_GE_SUM] THEN ASM_ARITH_TAC]);;

(* sub: (&m - &n) rem &p, split at the borrow. *)
let SUB_REM_LT = prove
 (`!p m n. 0 < p /\ m < p /\ n < p /\ m < n
           ==> ((&m:int) - &n) rem (&p) = &((m + p) - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m + p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&((m + p) - n):int = (&m + &p) - &n` ASSUME_TAC THENL
   [ASM_SIMP_TAC[INT_OF_NUM_SUB; INT_OF_NUM_ADD]; ALL_TAC] THEN
  MATCH_MP_TAC INT_REM_UNIQ THEN EXISTS_TAC `--(&1):int` THEN
  REWRITE_TAC[INT_ABS_NUM] THEN REPEAT CONJ_TAC THENL
   [UNDISCH_TAC `&((m + p) - n):int = (&m + &p) - &n` THEN CONV_TAC INT_ARITH;
    REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC;
    REWRITE_TAC[INT_OF_NUM_LT] THEN ASM_ARITH_TAC]);;

let SUB_REM_GE = prove
 (`!p m n. 0 < p /\ m < p /\ n < p /\ ~(m < n)
           ==> ((&m:int) - &n) rem (&p) = &(m - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&(m - n):int = &m - &n` ASSUME_TAC THENL
   [ASM_SIMP_TAC[INT_OF_NUM_SUB]; ALL_TAC] THEN
  MATCH_MP_TAC INT_REM_UNIQ THEN EXISTS_TAC `(&0):int` THEN
  REWRITE_TAC[INT_ABS_NUM] THEN REPEAT CONJ_TAC THENL
   [UNDISCH_TAC `&(m - n):int = &m - &n` THEN CONV_TAC INT_ARITH;
    REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC;
    REWRITE_TAC[INT_OF_NUM_LT] THEN ASM_ARITH_TAC]);;

let SUB_LT_SUM = prove
 (`!p m n t. n < p /\ m < n ==> ((t = (m + p) - n) <=> (t + n = m + p))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m + p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(ISPECL [`m + p:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `((m + p) - n) + n = m + p` THEN
    ASM_ARITH_TAC]);;

let SUB_GE_SUM = prove
 (`!m n t. ~(m < n) ==> ((t = m - n) <=> (t + n = m))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `n <= m` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(ISPECL [`m:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `(m - n) + n = m` THEN ASM_ARITH_TAC]);;

let SUB_REM_SPLIT = prove
 (`!p m n s.
       0 < p /\ m < p /\ n < p /\
       (m < n ==> s + n = m + p) /\
       (~(m < n) ==> s + n = m)
       ==> ((&m:int) - &n) rem (&p) = &s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `m < n` THENL
   [ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
    CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[SUB_LT_SUM];
    ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
    CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[SUB_GE_SUM]]);;

(* neg: (p - n) MOD p, split at n = 0. *)
let NEG_MOD_ZERO = prove
 (`!p n. 0 < p /\ n = 0 ==> (p - n) MOD p = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[SUB_0; MOD_REFL]);;

let NEG_MOD_NZ = prove
 (`!p n. 0 < p /\ n <= p /\ ~(n = 0) ==> (p - n) MOD p = (p - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC);;

let NEG_NZ_SUM = prove
 (`!p n t. n <= p ==> ((t = p - n) <=> (t + n = p))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC(ISPECL [`p:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `(p - n) + n = p` THEN ASM_ARITH_TAC]);;

let NEG_MOD_SPLIT = prove
 (`!p n s.
       0 < p /\ n <= p /\
       (n = 0 ==> s = 0) /\
       (~(n = 0) ==> s + n = p)
       ==> (p - n) MOD p = s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `n = 0` THENL
   [ASM_SIMP_TAC[NEG_MOD_ZERO] THEN ASM_ARITH_TAC;
    ASM_SIMP_TAC[NEG_MOD_NZ] THEN CONV_TAC SYM_CONV THEN
    ASM_SIMP_TAC[NEG_NZ_SUM] THEN ASM_ARITH_TAC]);;

let BRIDGE_SPEC_LEMMAS =
  [ADD_MOD_LT; ADD_MOD_GE; ADD_GE_SUM; ADD_MOD_SPLIT;
   SUB_REM_LT; SUB_REM_GE; SUB_LT_SUM; SUB_GE_SUM; SUB_REM_SPLIT;
   NEG_MOD_ZERO; NEG_MOD_NZ; NEG_NZ_SUM; NEG_MOD_SPLIT];;

(* ------------------------------------------------------------------------- *)
(* 1b. The reference function.                                               *)
(*                                                                           *)
(* `ref_add pw x y' is the whole modular specification of addition in one     *)
(* word operation: add, and subtract pw once if the sum overflowed or        *)
(* reached pw.  There is no curve constant here and no MOD: the single       *)
(* generic lemma ADD_REF_VAL carries the MOD, so every per-curve SAT         *)
(* instance is a pure word statement (`output = ref_add (word p) x y`) with  *)
(* `x < p' and `y < p' as bit-level hypotheses.                              *)
(* ------------------------------------------------------------------------- *)

let ref_add = new_definition
 `ref_add (pw:W word) (x:W word) (y:W word) =
    let s = word_add x y in
    if word_ult s x \/ word_ule pw s then word_sub s pw else s`;;

let MOD_SUB_ONE = prove
 (`!s q:num. q <= s /\ s < 2 * q ==> s MOD q = (s - q)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
  REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL
   [ASM_ARITH_TAC; ASM_ARITH_TAC]);;

let SUB_MOD = prove
 (`!s q m:num. q <= s /\ s < m ==> ((s + (m - q)) MOD m) = (s - q)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
  REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL
   [ASM_ARITH_TAC; ASM_ARITH_TAC]);;

(* Case: the sum overflowed or reached pw, so the machine subtracts. *)
let MOD_SUB_REF_A1 = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\ ((a + b) MOD m) < a
      ==> ((((a + b) MOD m) + (m - p)) MOD m) = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + b) < (2 * p)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) < a` ASSUME_TAC THENL
      [MP_TAC (ASSUME `((a + b) MOD m) < a`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_ARITH_TAC;
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `((((a + b) - m) + (m - p)) = ((a + b) - p))`
       ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(((a + b) - p) MOD m) = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] ]);;

let MOD_SUB_REF_A2 = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\ p <= ((a + b) MOD m)
      ==> ((((a + b) MOD m) + (m - p)) MOD m) = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + b) < (2 * p)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `p <= (a + b)` ASSUME_TAC THENL
      [MP_TAC (ASSUME `p <= ((a + b) MOD m)`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `(((a + b) + (m - p)) MOD m) = ((a + b) - p)`
       ASSUME_TAC THENL
      [MATCH_MP_TAC SUB_MOD THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[];
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `((((a + b) - m) + (m - p)) = ((a + b) - p))`
       ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(((a + b) - p) MOD m) = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] ]);;

(* Case: neither, so the machine keeps the sum. *)
let MOD_KEEP_REF = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\
      ~(((a + b) MOD m) < a) /\ ~(p <= ((a + b) MOD m))
      ==> (a + b) MOD m = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) < p` ASSUME_TAC THENL
      [MP_TAC (ASSUME `~(p <= ((a + b) MOD m))`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[];
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `((a + b) MOD m) < a` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     UNDISCH_TAC `~(((a + b) MOD m) < a)` THEN ASM_REWRITE_TAC[] ]);;

(* The one lemma that carries MOD; proved for every width and every pw. *)
let ADD_REF_VAL = prove
 (`!(pw:W word) (x:W word) (y:W word).
       0 < val pw /\ val x < val pw /\ val y < val pw
       ==> val(ref_add pw x y) = (val x + val y) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_LT_0; ARITH]; ALL_TAC] THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W) /\
    val(y:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_add; LET_DEF; LET_END_DEF] THEN BETA_TAC THEN
  REWRITE_TAC[WORD_ULT; WORD_ULE; VAL_WORD_ADD] THEN
  ASM_CASES_TAC
   `((val(x:W word) + val(y:W word)) MOD (2 EXP dimindex(:W))) < val(x:W word)`
   THENL
   [ ASM_REWRITE_TAC[] THEN
     REWRITE_TAC[VAL_WORD_SUB; VAL_WORD_ADD] THEN
     MATCH_MP_TAC MOD_SUB_REF_A1 THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[];
     ASM_CASES_TAC
      `val(pw:W word) <=
       ((val(x:W word) + val(y:W word)) MOD (2 EXP dimindex(:W)))`
      THENL
      [ ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[VAL_WORD_SUB; VAL_WORD_ADD] THEN
        MATCH_MP_TAC MOD_SUB_REF_A2 THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[];
        ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[VAL_WORD_ADD] THEN
        MATCH_MP_TAC MOD_KEEP_REF THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[] ] ]);;

(* the same statement for a modulus supplied as a numeral *)
let ADD_REF_VAL_WORD = prove
 (`!p (x:W word) (y:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x < p /\ val y < p
       ==> val(ref_add (word p : W word) x y) = (val x + val y) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  (* instantiate ADD_REF_VAL at pw = word p, then rewrite val(word p) = p in
     the theorem so its conclusion is syntactically the goal. *)
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`; `(y:W word)`] ADD_REF_VAL))) THEN
  ASM_REWRITE_TAC[]);;

let BRIDGE_REF_LEMMAS = [ADD_REF_VAL; ADD_REF_VAL_WORD];;
let BRIDGE_SPEC_LEMMAS = BRIDGE_SPEC_LEMMAS @ BRIDGE_REF_LEMMAS;;

(* ------------------------------------------------------------------------- *)
(* 2. Power-of-two scaling as a word join.                                   *)
(*                                                                           *)
(* `word_join' is free under bit-blasting (BIT_WORD_JOIN); a product by a    *)
(* power of two is instead expanded by WORDIFY_CONV into a full multiplier,  *)
(* which dominates the SAT cost.  Rewriting the shifts to joins is what      *)
(* makes the residue cheap, and it is also what removes the unconstrained-   *)
(* width problem: `word_join' has a free result type, so the width must be   *)
(* supplied here (`mk_word_ty').                                            *)
(* ------------------------------------------------------------------------- *)

let EXP2_NZ = prove
 (`!j:num. ~(2 EXP j = 0)`,
  GEN_TAC THEN REWRITE_TAC[EXP_EQ_0] THEN ARITH_TAC);;

let LT_EXP_MULT = prove
 (`!x j k:num. x < 2 EXP k ==> 2 EXP j * x < 2 EXP (j + k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[EXP_ADD] THEN
  REWRITE_TAC[LT_MULT_LCANCEL] THEN
  REWRITE_TAC[EXP_EQ_0; ARITH] THEN ASM_REWRITE_TAC[]);;

(* val(join x 0) = 2^w * val x, i.e. shifting left by a zero word. *)
let VAL_JOIN_ZERO = prove
 (`!x:M word. dimindex(:M) + dimindex(:N) = dimindex(:P)
              ==> val((word_join:M word->N word->P word) x (word 0)) =
                  2 EXP dimindex(:N) * val x`,
  REPEAT STRIP_TAC THEN
  ASM_SIMP_TAC[VAL_WORD_JOIN_SIMPLE; VAL_WORD_0; ADD_0]);;

(* the same statement one type level up, in the shape the residue has *)
let INT_JOIN_ZERO = prove
 (`!x:M word. dimindex(:M) + dimindex(:N) = dimindex(:P)
              ==> (&2:int) pow dimindex(:N) * &(val x) =
                  &(val((word_join:M word->N word->P word) x (word 0)))`,
  REPEAT STRIP_TAC THEN
  ASM_SIMP_TAC[VAL_JOIN_ZERO; GSYM INT_OF_NUM_MUL; INT_OF_NUM_POW]);;

let BITVAL_AS_VAL = prove
 (`!b. bitval b = val(word(bitval b):1 word)`,
  GEN_TAC THEN CONV_TAC SYM_CONV THEN
  MATCH_ACCEPT_TAC (INST_TYPE [`:1`, `:N`] VAL_WORD_BITVAL));;

(* ------------------------------------------------------------------------- *)
(* 3. Conversions.                                                           *)
(* ------------------------------------------------------------------------- *)

(* real equation over integer-valued atoms -> integer equation *)
let REAL_TO_INT_CONV =
  GEN_REWRITE_CONV DEPTH_CONV
   [GSYM int_of_num_th; GSYM int_neg_th; GSYM int_add_th; GSYM int_sub_th;
    GSYM int_mul_th; GSYM int_pow_th; GSYM int_eq];;

(* num equation -> int equation, with `&' pushed inside sum/product/power.    *)
(* INT_OF_NUM_ADD/MUL/POW are stated with `&' *outside* (`&m + &n = &(m + n)`), *)
(* so they must be used in the GSYM direction here; using them forwards folds  *)
(* the whole bignum back into a single `&(...)', which the shift-to-join       *)
(* conversion cannot see (measured: every post-simulation stage stayed SAT).   *)
let NUM_TO_INT_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV
   [GSYM INT_OF_NUM_EQ; GSYM INT_OF_NUM_LT; GSYM INT_OF_NUM_LE;
    GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; GSYM INT_OF_NUM_POW];;

(* (a + b) * c = a * c + b * c, needed because bignum_of_wordlist nests     *)
(* its shifts around a sum, not around a single digit.                       *)
let INT_DISTRIB_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV [INT_ADD_LDISTRIB; INT_ADD_RDISTRIB];;

(* (&2) pow k * &(val x) -> &(val(join x 0)) at the width this x forces.     *)
(* Bottom-up application gives 2^(64*(j+1)) for j nested shifts for free.     *)
let INT_JOIN_ZERO_TH x k =
  (* `dest_word_ty' is shadowed by Library/bitmatch.ml once the ARM base is
     loaded, so the width is read off the type constructor directly. *)
  let m = Num.int_of_num
    (dest_finty(match type_of x with
                | Tyapp("word",[n]) -> n
                | _ -> failwith "INT_JOIN_ZERO_TH: not a word")) in
  let inst = INST_TYPE
    [mk_finty(Num.num_of_int m), `:M`;
     mk_finty(Num.num_of_int k), `:N`;
     mk_finty(Num.num_of_int(m + k)), `:P`] INT_JOIN_ZERO in
  let th1 = SPEC x inst in
  let cond = lhand(concl th1) in
  let side =
    prove(cond,
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
  (* reduce dimindex(:N) on the left so the rule is syntactically applicable.  *)
  (* The left side of the equation is `&2 pow dimindex(:N) * &(val x)'; the     *)
  (* exponent is the *left* operand of that product, so the path is            *)
  (* LAND (LAND (RAND DIMINDEX)).  The old single LAND reached `&(val x)' and  *)
  (* raised DIMINDEX_CONV, which DEPTH_CONV silently swallowed, leaving every  *)
  (* shift unconverted and every SAT call SATISFIABLE.                        *)
  CONV_RULE (LAND_CONV(LAND_CONV(RAND_CONV DIMINDEX_CONV))) (MP th1 side);;

(* smallest b with n < 2^b, at least 1; used to place a literal operand in a
   word narrow enough that `val(word n)' is exact. *)
let bits_of_num n =
  let two = Num.num_of_int 2 and one = Num.num_of_int 1 in
  let rec go b m = if Num.le_num m n then go (b + 1) (Num.mult_num two m) else b in
  let b = go 0 one in
  Num.num_of_int (if b < 1 then 1 else b);;

let INT_SHIFT_TO_JOIN_CONV : conv =
  (* the second operand is `&(val x)', `&(bitval b)', or a *numeral*.  The
     numeral case matters: BRIDGE_SPLIT_CONDITIONS_TAC substitutes a carry by
     the literal 0 or 1, turning `&2 pow 64 * &(bitval c)' into
     `&2 pow 64 * &0'.  Without this case that equation could not be wordified
     at all, BITBLAST left it opaque, and the selected limb was free. *)
  let operand q =
    match q with
      Comb(Const("int_of_num",_),Comb(Const("val",_),x)) -> (x, REFL q)
    | Comb(Const("int_of_num",_),Comb(Const("bitval",_),_)) ->
        let bth = RAND_CONV (GEN_REWRITE_CONV I [BITVAL_AS_VAL]) q in
        (rand(rand(rand(concl bth))), bth)
    | Comb(Const("int_of_num",_),n) when is_numeral n ->
        let bits = bits_of_num (dest_numeral n) in
        let w = mk_comb(mk_const("word",[mk_finty bits, `:N`]), n)
        and v = mk_comb(mk_const("val",[mk_finty bits, `:N`]),
                        mk_comb(mk_const("word",[mk_finty bits, `:N`]), n)) in
        let val_th = prove(mk_eq(v,n),
          REWRITE_TAC[VAL_WORD] THEN
          CONV_TAC(LAND_CONV(RAND_CONV(RAND_CONV DIMINDEX_CONV))) THEN
          MATCH_MP_TAC MOD_LT THEN
          CONV_TAC(RAND_CONV NUM_EXP_CONV THENC NUM_LT_CONV)) in
        (w, AP_TERM `int_of_num:num->int` (SYM val_th))
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: operand" in
  let pow2 tm =
    match tm with
      Comb(Comb(Const("int_pow",_),two),n)
        when aconv two `(&2):int` && is_numeral n -> dest_small_numeral n
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: multiplier" in
  let mul_left p th =
    AP_TERM (mk_comb(`int_mul:int->int->int`, p)) th in
  let conv tm =
    match tm with
      Comb(Comb(Const("int_mul",_),p),q) when type_of tm = `:int` ->
        (match p with
           Comb(Comb(Const("int_pow",_),_),_) ->
             let k = pow2 p in
             let (x,bth) = operand q in
             TRANS (mul_left p bth) (INT_JOIN_ZERO_TH x k)
         | Comb(Const("int_neg",_),pt) ->
             (* accumulator equations carry the shifted flag negatively       *)
             let k = pow2 pt in
             let (x,bth) = operand q in
             let q' = rand(concl bth) in
             let bth2 = mul_left p bth in
             let negth = AP_TERM `(int_neg):int->int` (INT_JOIN_ZERO_TH x k) in
             TRANS bth2 (TRANS (SPECL [pt; q'] INT_MUL_LNEG) negth)
         | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: multiplier") 
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV" in
  conv;;

let BRIDGE_SHIFTS_TO_JOINS_CONV = DEPTH_CONV INT_SHIFT_TO_JOIN_CONV;;

(* ------------------------------------------------------------------------- *)
(* 2b. A bignum digit sum as one word.                                       *)
(*                                                                           *)
(* `bignum_of_wordlist' and BIGNUM_DIGITIZE both hand back a flat sum        *)
(*                                                                           *)
(*   val w0 + 2^k * val w1 + 2^(2k) * val w2 + ... + 2^(k*(n-1)) * val w{n-1} *)
(*                                                                           *)
(* over words w0..w{n-1} of one limb width k.  The reference lemmas are      *)
(* stated about ONE word, so the sum has to become a word.  Folding the      *)
(* digits from the most significant end through `word_join' does that:       *)
(*                                                                           *)
(*   val(w1)                  = val w1                                        *)
(*   val(join(acc) w0)        = 2^k * val acc + val w0                       *)
(*                                                                           *)
(* by VAL_WORD_JOIN_SIMPLE, whose only side condition is the dimindex one.   *)
(* The limb width k is read off the words and the limb count from the sum,   *)
(* so nothing here assumes 64 bits or four limbs.                            *)
(* ------------------------------------------------------------------------- *)

let bridge_word_width ty =
  match ty with
  | Tyapp("word",[n]) -> Num.int_of_num (dest_finty n)
  | _ -> failwith "bridge_word_width: not a word type";;

let bridge_finty k = mk_finty (Num.num_of_int k);;

(* word_join with the result width made explicit: it is a type argument, not  *)
(* something HOL infers, so it must be supplied (the same reason             *)
(* INT_JOIN_ZERO_TH supplies `:P').                                          *)
let BRIDGE_WJOIN (x:term) (y:term) =
  let mx = bridge_word_width (type_of x)
  and my = bridge_word_width (type_of y) in
  mk_comb(mk_comb(mk_const("word_join",
      [bridge_finty mx, `:M`; bridge_finty my, `:N`;
       bridge_finty (mx + my), `:P`]), x), y);;

(* |- val(join x y) = 2 EXP k * val x + val y, with k = width of y reduced  *)
let BRIDGE_VAL_JOIN_STEP (x:term) (y:term) =
  let mx = bridge_word_width (type_of x)
  and my = bridge_word_width (type_of y) in
  let inst = INST_TYPE [bridge_finty mx, `:M`; bridge_finty my, `:N`;
                        bridge_finty (mx + my), `:P`] VAL_WORD_JOIN_SIMPLE in
  let th = SPECL [x; y] inst in
  let side = prove(lhand (concl th),
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
  CONV_RULE (RAND_CONV(LAND_CONV(LAND_CONV(RAND_CONV DIMINDEX_CONV))))
            (MP th side);;

(* the little-endian word list of a flat digit sum, in either associativity  *)
let BRIDGE_DIGIT_TERMS tm =
  let rec addends t =
    match t with
    | Comb(Comb(Const("+",_),_),_) -> addends (lhand t) @ addends (rand t)
    | _ -> [t] in
  let dest_val t =
    match t with
    | Comb(Const("val",_),w) -> w
    | _ -> failwith "BRIDGE_DIGIT_TERMS: not `val w'" in
  let dest_pow t =
    match t with
    | Comb(Comb(Const("EXP",_),two),n) when aconv two `2` ->
        (ignore (dest_small_numeral n); ())
    | _ -> failwith "BRIDGE_DIGIT_TERMS: not `2 EXP k'" in
  match addends tm with
  | [] -> failwith "BRIDGE_DIGIT_TERMS: empty"
  | first :: rest ->
      let w0 = dest_val first in
      let ws = map (fun t ->
          match t with
          | Comb(Comb(Const("*",_),p),v) -> (dest_pow p; dest_val v)
          | _ -> failwith "BRIDGE_DIGIT_TERMS: not `2^k * val w'") rest in
      w0 :: ws;;

let bridge_join_of_words ws =
  match List.rev ws with
  | [] -> failwith "bridge_join_of_words: empty"
  | last :: rest ->
      List.fold_left (fun acc w -> BRIDGE_WJOIN acc w) last rest;;

(* |- val(join of ws) = flat                                                      *)
let BRIDGE_VAL_JOIN_FOLD (ws:term list) (flat:term) =
  let j = bridge_join_of_words ws in
  let rec steps = function
    | [] | [_] -> []
    | w :: (_ :: _ as rest) ->
        BRIDGE_VAL_JOIN_STEP (bridge_join_of_words rest) w :: steps rest in
  let sts = steps ws in
  prove(mk_eq(mk_comb(mk_const("val",
      [bridge_finty (bridge_word_width (type_of j)), `:N`]), j), flat),
    REWRITE_TAC sts THEN CONV_TAC NUM_REDUCE_CONV THEN ARITH_TAC);;

(* (the word, |- val word = flat sum)                                            *)
let BRIDGE_WORD_OF_DIGITS tm =
  let ws = BRIDGE_DIGIT_TERMS tm in
  (bridge_join_of_words ws, BRIDGE_VAL_JOIN_FOLD ws tm);;

(* whole-term conversion from any of the three spec types to a word residue *)
let BRIDGE_TO_WORD_CONV =
  REAL_TO_INT_CONV THENC NUM_TO_INT_CONV THENC INT_DISTRIB_CONV THENC
  BRIDGE_SHIFTS_TO_JOINS_CONV;;

(* ------------------------------------------------------------------------- *)
(* 4. Case splitting on the conditionals the simulator leaves behind.        *)
(*                                                                           *)
(* The conditions may sit in the goal (the selected limb of the written      *)
(* value) or in an accumulator equation (a selected mask word).  Both are    *)
(* reduced by the same recursive split, and the condition itself stays as a *)
(* bit-blastable hypothesis, so SAT can see that the branch is consistent.   *)
(* ------------------------------------------------------------------------- *)

let bridge_conditions tm =
  map (fun t -> rand(rator(rator t))) (find_terms is_cond tm);;

let rec BRIDGE_SPLIT_CONDITIONS_TAC (asl,w) =
  let conds = bridge_conditions w @
              List.concat (map (fun (_,th) -> bridge_conditions(concl th)) asl) in
  match conds with
  | [] -> ALL_TAC (asl,w)
  | c::_ ->
      let truerule = ASSUME c
      and falserule = EQF_INTRO (ASSUME (mk_neg c)) in
      let close rule =
        RULE_ASSUM_TAC(REWRITE_RULE[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        CONV_TAC(REWRITE_CONV[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        BRIDGE_SPLIT_CONDITIONS_TAC in
      (ASM_CASES_TAC c THENL [close truerule; close falserule]) (asl,w);;

(* The same split, but the branch condition is *retained* as a hypothesis.
   REWRITE_RULE reads a non-equational theorem `|- c' as the rule `c -> T', so
   the version above rewrites the case hypothesis itself to `true' and the
   branch information is lost from the assumptions (it survives only where a
   lemma restates it arithmetically, as ADD_MOD_LT / SUB_LT_SUM do).  A route
   that carries the condition in the word goal -- the reference route's
   `ref_add' conditional -- needs the fact itself in the SAT instance. *)
let rec BRIDGE_SPLIT_CONDITIONS_KEEP_TAC (asl,w) =
  let conds = bridge_conditions w @
              List.concat (map (fun (_,th) -> bridge_conditions(concl th)) asl) in
  match conds with
  | [] -> ALL_TAC (asl,w)
  | c::_ ->
      let close rule fact =
        RULE_ASSUM_TAC(REWRITE_RULE[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        CONV_TAC(REWRITE_CONV[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        ASSUME_TAC fact THEN
        BRIDGE_SPLIT_CONDITIONS_KEEP_TAC in
      (ASM_CASES_TAC c THENL
        [close (ASSUME c) (ASSUME c);
         close (EQF_INTRO (ASSUME (mk_neg c))) (ASSUME (mk_neg c))])
      (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 5. Eliminate the specification variables from their digit expansions.     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_HAS_VAL tm =
  mem "val" (map (fst o dest_const)
    (find_terms (fun t -> can (fst o dest_const) t) tm));;

let rec ELIM_DIGIT_EQS_TAC (asl,w) =
  let pick = ref None in
  do_list (fun (_,th) ->
    let tm = concl th in
    if is_eq tm && type_of (lhand tm) = `:num` && not (is_var tm) then
      let (l,r) = dest_eq tm in
      if is_var l && free_in l w && not (free_in l r) then pick := Some th
      else if is_var r && free_in r w && not (free_in r l) then
        pick := Some (SYM th)) asl;
  match !pick with
  | None -> ALL_TAC (asl,w)
  | Some th -> (SUBST_ALL_TAC th THEN ELIM_DIGIT_EQS_TAC) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 6. Certified-SAT close of the word residue.                               *)
(*                                                                           *)
(* BITBLAST_THEN consumes only word-level content; any atom it cannot expand *)
(* becomes a free proposition and the residue comes back SAT, so everything  *)
(* that is not word-level must be gone before the call.  The residue is      *)
(* presented as one closed implication so that no hypothesis is lost.        *)
(* ------------------------------------------------------------------------- *)

(* ------------------------------------------------------------------------- *)
(* 6a. Hypothesis-cone slicing before the blast (XV.B).                      *)
(*                                                                           *)
(* The certified close pays ~28 primitive inferences per bit-blasted         *)
(* subterm, and the blasted term is built from the *hypotheses*, not from    *)
(* the goal (IX.66: the word goal has 51 subterms at the bridge entry, the   *)
(* bit-blasted term ~1.99M).  So the cost is governed by the hypothesis set. *)
(*                                                                           *)
(* Slicing keeps the connected component of the goal under "shares a free    *)
(* variable with", transitively, seeded by the goal's free variables.  A     *)
(* hypothesis outside that component shares no variable, transitively, with  *)
(* the conclusion; proving `(conj S) ==> w` for S subset of the hypotheses   *)
(* and applying MP only to S still yields `|- w` with the same conclusion.   *)
(* A smaller hypothesis set makes the obligation *stronger*, never weaker,   *)
(* so dropping hypotheses cannot produce a false theorem -- it can only fail  *)
(* to close.  That is why the fallback below is mandatory for a              *)
(* *mathematical* failure and why an incompleteness result is a legitimate    *)
(* outcome, not a bug.  XVI.D classifies the failure first: a resource-      *)
(* exhausted attempt (out of memory, stack overflow, timeout, signal) is      *)
(* reported and re-raised, never retried against the larger full set.        *)
(*                                                                           *)
(* The criterion is syntactic (free-variable sharing), not semantic.  It is  *)
(* sound and deterministic; it is not complete, and it may keep hypotheses   *)
(* that are mathematically irrelevant.  It never drops one it cannot         *)
(* justify structurally, which is why a failure is a fallback.               *)
(*                                                                           *)
(* `TEKMERION_SLICE_CONTROL' exists only for the S3/XV.B3 refutation and for   *)
(* the class diagnostics: `keep-none' removes every hypothesis, `drop-largest' *)
(* removes the largest kept one, `drop-non-eq' keeps only equations, `drop-one' *)
(* removes the last kept one, and `only-true'/`drop-true'/`drop-nonoverlap'    *)
(* isolate one syntactic class on the full set.  Every one of them makes the  *)
(* obligation stronger and can only turn a success into a fallback; none can  *)
(* weaken what is proved.  Unset, the criterion is the one above.             *)
(* ------------------------------------------------------------------------- *)

let rec bridge_term_size tm =
  (match tm with
   | Comb(s,t) -> 1 + bridge_term_size s + bridge_term_size t
   | Abs(_,b) -> 1 + bridge_term_size b
   | _ -> 1);;

let bridge_slice_control =
  try Sys.getenv "TEKMERION_SLICE_CONTROL" with Not_found -> "";;

let bridge_slice_debug =
  try Sys.getenv "TEKMERION_SLICE_DEBUG" = "1" with Not_found -> false;;

(* `--mode phase' sets this, so a SLICE line names its task.  It is inert and  *)
(* unread in a normal answer, which prints no measurement lines at all.       *)
let bridge_slice_task = ref "unknown";;

let bridge_slice_note fmt =
  Printf.ksprintf
    (fun s ->
       if !csat_mark_enabled then (print_string s; print_newline (); flush stdout))
    fmt;;

(* The connected component of the goal under "shares a free variable with",
   transitively, in the original order of `asl'.  Terms are compared
   structurally; `frees' returns the free `Var' nodes of a conclusion. *)
let bridge_slice_hyps hths w =
  let hs = Array.of_list hths in
  let n = Array.length hs in
  let fv = Array.map (fun th -> frees (concl th)) hs in
  let reach = ref (frees w) in
  let in_reach v = List.exists (fun x -> x = v) !reach in
  let kept = Array.make n false in
  let changed = ref true in
  while !changed do
    changed := false;
    for i = 0 to n - 1 do
      if not kept.(i) && List.exists in_reach fv.(i) then begin
        kept.(i) <- true;
        List.iter (fun v -> if not (in_reach v) then reach := v :: !reach) fv.(i);
        changed := true
      end
    done
  done;
  let out = ref [] in
  Array.iteri (fun i th -> if kept.(i) then out := th :: !out) hs;
  List.rev !out;;

(* The S3 control: one deliberate over-slice.  A no-op unless the environment
   asked for it.  `only-true', `drop-true', `drop-nonoverlap' and
   `drop-largest' are diagnostics: they apply to the full set (or, for
   `drop-largest', to one kept hypothesis), so the effect of one syntactic class
   can be isolated.  `full' disables the slice entirely; it exists only to
   re-measure the pre-slice (IX.63) baseline, which is the full obligation the
   SAT close had before IX.69, not a weakened one. *)
let bridge_has_nonoverlap th =
  List.exists
    (fun t -> try fst (dest_const t) = "nonoverlapping_modulo" with _ -> false)
    (find_terms (fun _ -> true) (concl th));;

let bridge_slice_forced hths kept =
  match bridge_slice_control with
  | "full" -> hths
  | "keep-none" -> []
  | "drop-one" ->
      (match List.rev kept with [] -> [] | _ :: rest -> List.rev rest)
  | "drop-non-eq" -> List.filter (fun th -> is_eq (concl th)) kept
  | "drop-largest" ->
      (match kept with
       | [] -> []
       | h :: tl ->
           let sz th = bridge_term_size (concl th) in
           let big = List.fold_left (fun a b -> if sz b > sz a then b else a) h tl in
           List.filter (fun th -> not (th == big)) kept)
  | "only-true" -> List.filter (fun th -> concl th = `T`) hths
  | "drop-true" -> List.filter (fun th -> not (concl th = `T`)) hths
  | "drop-nonoverlap" -> List.filter (fun th -> not (bridge_has_nonoverlap th)) hths
  | _ -> kept;;

(* ------------------------------------------------------------------------- *)
(* 6a'. Failure taxonomy for the sliced attempt (XVI.D).                     *)
(*                                                                           *)
(* A failed slice has one of five outcomes.  Only one of them may retry the   *)
(* full hypothesis set:                                                       *)
(*                                                                           *)
(*   closed        the attempt returned a theorem; nothing to report.         *)
(*   mathematical  the slice was too small, and the failure carries a shape *)
(*                 on the explicit allow-list below (a SAT report or the     *)
(*                 named slice-too-strong marker); retry the full set.       *)
(*   unsupported   the input is outside the close's shape; report and stop.  *)
(*   resource      out of memory, stack overflow, timeout, or a signal       *)
(*                 death (exit >= 128, or 124 from a timeout wrapper);       *)
(*                 report and stop.  Retrying at a larger budget is a       *)
(*                 decision recorded elsewhere, never an automatic retry.     *)
(*   internal      a kernel/procedure sanity failure, a Failure whose text    *)
(*                 is not on the allow-list (a broken rewrite, a missing     *)
(*                 lemma, a violated invariant all look like this), or an    *)
(*                 unknown exception; report and re-raise.                    *)
(*                                                                           *)
(* A generic `Failure' is *not* evidence of a mathematical failure.  Only a   *)
(* message matching a recognised mathematical shape retries; everything else *)
(* is internal and propagates.                                               *)
(*                                                                           *)
(* Classification is a separate, pure function so it can be tested outside   *)
(* HOL Light: `tests/bridge_failure_selftest.sh` extracts the block between  *)
(* the markers below and runs it with plain OCaml.                           *)
(* ------------------------------------------------------------------------- *)

(* BEGIN BRIDGE_FAILURE_STANDALONE *)
let bridge_failure_has_prefix p s =
  let lp = String.length p in
  String.length s >= lp && String.sub s 0 lp = p;;

let bridge_failure_contains needle s =
  let ln = String.length needle and n = String.length s in
  let rec go i =
    if i + ln > n then false
    else if String.sub s i ln = needle then true
    else go (i + 1) in
  ln = 0 || go 0;;

(* The *allow-list* of recognised mathematical failure shapes.  A failure    *)
(* retries the full hypothesis set only when its message matches one of      *)
(* these; `None' means "not a recognised mathematical failure".              *)
(*                                                                           *)
(*   solver-sat        cadical reported SATISFIABLE (exit 10): the slice was *)
(*                     too strong to prove, which is a mathematical outcome. *)
(*   slice-too-strong  an explicit marker that a slice obligation was a     *)
(*                     strictly stronger instance of the goal.              *)
let bridge_math_failure_shape s =
  if bridge_failure_has_prefix "CSAT: cadical did not report UNSAT, exit 10" s
  then Some "solver-sat"
  else if bridge_failure_contains "SATISFIABLE" s then Some "solver-sat"
  else if bridge_failure_has_prefix "SLICE_TOO_STRONG" s then
    Some "slice-too-strong"
  else None;;

(* [IX.78] The classifier returns a portable triple `(kind, detail, limit)'
   with `kind' one of "mathematical", "unsupported", "resource", "internal".
   It used polymorphic variants, which cannot live in this file: the emitted
   answer is preprocessed by HOL Light's camlp5r (revised syntax), where a
   backtick starts a term quotation, so a variant constructor is a parse error
   rather than a value.  The same block is also compiled by plain OCaml in
   `tests/bridge_failure_selftest.sh'.  A string-tagged tuple is the only
   representation that both readers accept.  (Taken from
   `wip/xvi-f2-carry-range' and verified by building an answer, not assumed.) *)
let bridge_failure_class ?(timeout=false) (e:exn) =
  let has_prefix = bridge_failure_has_prefix in
  let exit_code s =
    let needle = "exit " and n = String.length s in
    let ln = String.length needle in
    let rec find i =
      if i + ln > n then None
      else if String.sub s i ln = needle then Some (i + ln)
      else find (i + 1) in
    match find 0 with
    | None -> None
    | Some j ->
        let rec digits k =
          if k < n && s.[k] >= '0' && s.[k] <= '9' then digits (k + 1) else k in
        let k = digits j in
        if k = j then None
        else (try Some (int_of_string (String.sub s j (k - j))) with _ -> None) in
  let classify e =
    match e with
    | Out_of_memory -> ("resource", "memory", "address space (RLIMIT_AS)")
    | Stack_overflow -> ("resource", "stack", "OCaml stack limit")
    | Sys.Break -> ("resource", "interrupt", "Sys.Break")
    | Invalid_argument s -> ("unsupported", s, "")
    | Failure s ->
        let unsupported = "unsupported:" in
        if has_prefix unsupported s then
          ("unsupported",
           String.sub s (String.length unsupported)
             (String.length s - String.length unsupported), "")
        else if has_prefix "CSAT_PROVE: Sanity check" s ||
                has_prefix "CSAT_REFUTE: Sanity check failure" s then
          ("internal", s, "")
        else
          (match exit_code s with
           | Some 124 -> ("resource", "timeout", "exit 124")
           | Some rc when rc >= 128 ->
               ("resource", "signal", "exit " ^ string_of_int rc)
           | _ ->
               (match bridge_math_failure_shape s with
                | Some _ -> ("mathematical", s, "")
                | None -> ("internal", "unrecognised Failure: " ^ s, "")))
    | e -> ("internal", Printexc.to_string e, "") in
  if timeout then ("resource", "timeout", "wall-clock budget")
  else classify e;;

(* The fallback counter is part of the tested surface: a resource exhaustion
   must leave it at zero. *)
let bridge_fallback_count = ref 0;;

let bridge_slice_retry ~task ~kept ~total ~attempt ~fallback ~note =
  try attempt ()
  with e ->
    (match bridge_failure_class e with
     | ("mathematical", _, _) ->
         note (Printf.sprintf "SLICE fallback=%s reason=mathematical kept=%d/%d"
                 task kept total);
         incr bridge_fallback_count;
         fallback ()
     | ("unsupported", what, _) ->
         note (Printf.sprintf "CSAT unsupported=%s kept=%d/%d" what kept total);
         raise e
     | ("resource", which, limit) ->
         note (Printf.sprintf "CSAT capped=%s limit=%s kept=%d/%d"
                 which limit kept total);
         raise e
     | ("internal", why, _) ->
         note (Printf.sprintf "CSAT internal=%s" why);
         raise e
     | (_, _, _) -> raise e);;
(* END BRIDGE_FAILURE_STANDALONE *)

let BRIDGE_CSAT_TAC : tactic =
  fun (asl,w) ->
    let hths = map snd asl in
    let total = List.length hths in
    let component = bridge_slice_hyps hths w in
    if bridge_slice_debug then
      List.iteri
        (fun i th ->
           let tm = concl th in
           let s = string_of_term tm in
           let s = if String.length s > 240 then String.sub s 0 240 ^ "..." else s in
           bridge_slice_note "SLICE_HYP %d/%d kept=%d size=%d frees=%d %s"
             (i + 1) total (if List.memq th component then 1 else 0)
             (bridge_term_size tm) (List.length (frees tm)) s)
        hths;
    let kept = bridge_slice_forced hths component in
    let keptn = List.length kept in
    bridge_slice_note "SLICE kept=%d/%d task=%s" keptn total !bridge_slice_task;
    (* The old tail was `MP_TAC th THEN ASM_REWRITE_TAC[]'.  That rewrites the
       antecedents away but leaves `w` itself as the goal, so the tactic
       reported success while never closing anything (measured: the four SAT
       refutations all succeeded and four goals remained).  Chaining MP with
       the produced assumption theorems yields `|- w` directly. *)
    let close hs =
      let imp = itlist (fun a b -> mk_imp(a,b)) (map concl hs) w in
      let th = prove(imp, CSAT_TAC) in
      List.fold_left (fun acc hth -> MP acc hth) th hs in
    let th' =
      if keptn = total then close hths
      else
        bridge_slice_retry
          ~task:(!bridge_slice_task) ~kept:keptn ~total
          ~attempt:(fun () -> close kept)
          ~fallback:(fun () -> close hths)
          ~note:(fun s -> bridge_slice_note "%s" s) in
    ACCEPT_TAC th' (asl,w);;

(* everything that precedes the SAT call, on the goal *)
let BRIDGE_PREPARE_TAC (expand:tactic) : tactic =
  fun g ->
    (BRIDGE_SPLIT_CONDITIONS_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV) g;;

let BRIDGE_FINISH_TAC expand : tactic =
  fun g -> (BRIDGE_PREPARE_TAC expand THEN BRIDGE_CSAT_TAC) g;;

(* the same, keeping every branch condition as a hypothesis *)
let BRIDGE_FINISH_KEEP_TAC expand : tactic =
  fun g ->
    (BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV THEN
     BRIDGE_CSAT_TAC) g;;

(* ------------------------------------------------------------------------- *)
(* 6b. The algebraic close (IX.70, recovering the IX.67 WIP of 0336cb2).     *)
(*                                                                           *)
(* STATUS (IX.70): EXPERIMENTAL, OPT-IN, DOES NOT CLOSE.  Recovered and      *)
(* repaired, this route still fails on `arm/add_p25519' (Stack_overflow in   *)
(* `ASM_INT_ARITH_TAC' on the first residual; the verbatim goal and          *)
(* hypotheses are in `research/receipts/ix70-algebraic-close.md').  The      *)
(* mathematics below is sound (rewrites and a proof-producing decision       *)
(* procedure only; no new axioms, no CHEAT_TAC), and the same linear system  *)
(* *is* closed by `INT_ARITH' when the top carry's integrality is supplied   *)
(* as a disjunction (receipt, probe `close1_full_c8', 0.48 s).  The blocker   *)
(* is the procedure/encoding at this size, not a missing identity.  The      *)
(* emitter therefore selects this entry point only when                 *)
(* `TEKMERION_ALG_CLOSE=<task id>' is set; default answers are unchanged.    *)
(* The generic fix is the carry-conservation lemma of XV.E1, not a bigger    *)
(* call to `INT_ARITH' (XV.D1).                                             *)
(*                                                                           *)
(* The residue `BRIDGE_CSAT_TAC' decides is a *value-level* identity: every   *)
(* fact it needs is a library lemma about `val', plus linear arithmetic over  *)
(* the limb values.  Bit-blasting is not required.  The obligation is         *)
(*                                                                           *)
(*   &(val (word_add M N)) = &(val W)                  (no correction),      *)
(*   &(val (word_sub (word_add M N) (word p))) = &(val W)  (correction),     *)
(*                                                                           *)
(* where `M', `N' and `W' are word_join nestings of the limb words, together  *)
(* with the accumulator's per-limb equations and the input range conditions.  *)
(* The route is: expand the joins into weighted `val' sums, expand the        *)
(* machine add/sub through `INT_VAL_WORD_ADD_CASES'/                        *)
(* `INT_VAL_WORD_SUB_CASES' (which state the wrap as a conditional), split    *)
(* the conditionals, read the branch's boolean carry flags into their         *)
(* `bitval' values, add the word-domain bounds `0 <= val w < 2^dimindex', and  *)
(* hand the result to integer arithmetic -- which is where it stops.          *)
(* Nothing depends on the limb width or the number of limbs: the recursion is *)
(* the join nesting and the coefficients come out of the goal.  Only the      *)
(* modulus numeral is supplied by the caller, exactly as in the SAT path.     *)
(*                                                                           *)
(* Differences from the unverified IX.67 WIP are marked [IX.70]; each was     *)
(* needed to make the route *reach* the arithmetic and each is a generic      *)
(* step, not a p25519 special case.                                          *)
(* ------------------------------------------------------------------------- *)

(* |- val(join x y) = 2 EXP k * val x + val y, unconditionally, at the width
   the join actually has.  BRIDGE_VAL_JOIN_STEP already discharges the
   dimindex side condition.  TOP_DEPTH: the rewrite produces new `val ...'
   subterms on its right-hand side, so a nested join only unfolds completely
   if the result is visited again. *)
let rec BRIDGE_VAL_JOIN_CONV (tm:term) : thm =
  match tm with
  | Comb(Const("val",_), Comb(Comb(Const("word_join",_),a),b)) ->
      CONV_RULE (RAND_CONV (TRY_CONV BRIDGE_VAL_JOIN_CONV) THENC
                 LAND_CONV (RAND_CONV (TRY_CONV BRIDGE_VAL_JOIN_CONV)))
                (BRIDGE_VAL_JOIN_STEP a b)
  | _ -> failwith "BRIDGE_VAL_JOIN_CONV";;

let BRIDGE_VAL_JOIN_DEPTH_CONV : conv = DEPTH_CONV BRIDGE_VAL_JOIN_CONV;;

(* |- val(word n) = n for a numeral n that fits the word, at that word's
   width.  VAL_WORD_EQ is the library lemma; only its side condition is
   discharged here, numerically. *)
let BRIDGE_VAL_WORD_CONV : conv =
  let one tm =
    match tm with
    | Comb(Const("val",_), (Comb(Const("word",_), n) as w)) when is_numeral n ->
        let bits = bridge_word_width (type_of w) in
        let th0 = ISPEC n (INST_TYPE [bridge_finty bits, `:N`] VAL_WORD_EQ) in
        let side = prove(lhand (concl th0),
          CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC NUM_REDUCE_CONV)) in
        MP th0 side
    | _ -> failwith "BRIDGE_VAL_WORD_CONV" in
  DEPTH_CONV one;;

(* `bit (w-1) x' (the x86 correction tests the top bit) as a bound on `val x'.
   `MSB_VAL' states the index as `dimindex(:N) - 1', which does not match the
   reduced numeral in the goal, so the instance is built at the word's own type
   and reduced; the reduction is on the *num* form (`MSB_VAL'), because
   `DEPTH_CONV' over `MSB_INT_VAL''s `&2 pow k' recurses without bound
   (measured: stack overflow). *)
let BRIDGE_BIT_MSB_CONV : conv =
  let one tm =
    match tm with
    | Comb(Comb(Const("bit",_), k), w) when is_numeral k ->
        let bits = bridge_word_width (type_of w) in
        if not (bits >= 1 && Num.eq_num (dest_numeral k) (Num.num_of_int (bits - 1)))
        then failwith "BRIDGE_BIT_MSB_CONV: not the top bit" else
        let th = CONV_RULE (DEPTH_CONV DIMINDEX_CONV)
                   (SPEC w (INST_TYPE [bridge_finty bits, `:N`] MSB_VAL)) in
        let e1 = NUM_REDUCE_CONV
                   (mk_binop `(-):num->num->num`
                      (mk_numeral (Num.num_of_int bits))
                      (mk_numeral (Num.num_of_int 1))) in
        let th = REWRITE_RULE[e1] th in
        let e2 = NUM_REDUCE_CONV
                   (mk_binop `(EXP):num->num->num` `2`
                      (mk_numeral (Num.num_of_int (bits - 1)))) in
        REWRITE_RULE[e2] th
    | _ -> failwith "BRIDGE_BIT_MSB_CONV" in
  DEPTH_CONV one;;

(* [IX.70] The WIP normalised the assumptions only through the shifts and
   never rewrote the machine add/sub or the unsigned comparisons.  Two
   consequences, both measured on arm/add_p25519:
     - `word_ult s x \/ word_ule pw s' (the correction condition) stayed a
       word-level disjunction and the arithmetic could not use it;
     - the goal kept `&(val (word_add ...))' opaque, so the wrap-around case of
       `INT_VAL_WORD_ADD_CASES' was never available to the procedure.
   The normalisation below is generic: it is a confluence-free rewrite to the
   integer fragment, run on the goal and every assumption. *)
let BRIDGE_ALG_NORM_ASSUM (th:thm) : thm =
  let th = REWRITE_RULE[WORD_ULT; WORD_ULE; VAL_WORD_0; VAL_WORD_BITVAL;
                        GSYM VAL_EQ_0] th in
  let th = CONV_RULE BRIDGE_BIT_MSB_CONV th in
  let th = CONV_RULE NUM_TO_INT_CONV th in
  let th = CONV_RULE BRIDGE_VAL_JOIN_DEPTH_CONV th in
  let th = CONV_RULE BRIDGE_VAL_WORD_CONV th in
  let th = REWRITE_RULE[INT_VAL_WORD_ADD_CASES; INT_VAL_WORD_SUB_CASES] th in
  let th = CONV_RULE BRIDGE_VAL_JOIN_DEPTH_CONV th in
  let th = REWRITE_RULE[VAL_WORD_0; VAL_WORD_BITVAL] th in
  let th = CONV_RULE BRIDGE_VAL_WORD_CONV th in
  let th = CONV_RULE (DEPTH_CONV DIMINDEX_CONV) th in
  let th = CONV_RULE NUM_TO_INT_CONV th in
  CONV_RULE INT_REDUCE_CONV th;;

let BRIDGE_ALG_NORM_TAC : tactic =
  fun g ->
    (RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
     REWRITE_TAC[WORD_ULT; WORD_ULE; VAL_WORD_0; VAL_WORD_BITVAL;
                 GSYM VAL_EQ_0] THEN
     CONV_TAC NUM_TO_INT_CONV THEN
     CONV_TAC BRIDGE_VAL_JOIN_DEPTH_CONV THEN
     CONV_TAC BRIDGE_VAL_WORD_CONV THEN
     REWRITE_TAC[INT_VAL_WORD_ADD_CASES; INT_VAL_WORD_SUB_CASES] THEN
     CONV_TAC BRIDGE_VAL_JOIN_DEPTH_CONV THEN
     REWRITE_TAC[VAL_WORD_0; VAL_WORD_BITVAL] THEN
     CONV_TAC BRIDGE_VAL_WORD_CONV THEN
     CONV_TAC (DEPTH_CONV DIMINDEX_CONV) THEN
     CONV_TAC NUM_TO_INT_CONV THEN
     CONV_TAC INT_REDUCE_CONV) g;;

(* [IX.70] A branch condition kept as a boolean fact (for example
   `carry_s13') also fixes the value of `bitval carry_s13'.  The WIP left the
   two unrelated, so an impossible branch such as "the select took the
   corrected word but ref_add did not correct" was not refutable.  The rewrite
   uses the branch fact *as an assumption* (not via `prove', which would have
   to discharge it), so it is contextual and always available here. *)
let BRIDGE_BITVAL_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("bitval",_),_) -> true
    | _ -> false) tm;;

let BRIDGE_DECIDE_BITVALS_TAC : tactic =
  fun (asl,w) ->
    let atoms = setify
      (BRIDGE_BITVAL_ATOMS w @
       List.concat (map (fun (_,th) -> BRIDGE_BITVAL_ATOMS (concl th)) asl)) in
    let rules = List.fold_right (fun t acc ->
      match t with
      | Comb(_,b) ->
          (match List.find_opt (fun (_,th) -> concl th = b) asl with
           | Some(_,th) -> th :: acc
           | None ->
               (match List.find_opt (fun (_,th) -> concl th = mk_neg b) asl with
                | Some(_,th) -> EQF_INTRO th :: acc
                | None -> acc))
      | _ -> acc) atoms [] in
    if rules = [] then ALL_TAC (asl,w)
    else
      let rs = rules @ [BITVAL_CLAUSES] in
      (RULE_ASSUM_TAC (REWRITE_RULE rs) THEN REWRITE_TAC rs) (asl,w);;

(* [IX.70] INT_ARITH/ARITH_RULE reason over the *reals* (the error text is
   `linear_ineqs: no contradiction'): `0 <= c <= 1' does not make a carry
   integral, so the procedure cannot conclude `c = 0' even though the chain
   forces it.  The fix is to case-split the one carry whose integrality is
   load-bearing -- the carry *out of the most significant limb's addition*,
   i.e. the carry with the limb weight 2^k on the side of the hypothesis that
   also contains the highest-weighted input atom.  In every branch here the
   corrected carry (the selection flag) is already decided by a branch fact, so
   only the raw add's top carry remains.  The rule is structural: no limb
   width and no numeral is named.  Splitting every undecided bitval instead is
   exponential in the number of carries and was measured to exhaust memory on
   this obligation. *)
let BRIDGE_NUM_OF_COEF t =
  try Some(dest_numeral t) with _ -> None;;

(* weight of `atom' in `tm', counting numerals as multipliers: the nested form
   2^k*(2^k*(2^k*a+b)+c)+d gives a the weight 2^(3k). *)
let rec BRIDGE_TERM_WEIGHT atom tm =
  if aconv tm atom then Num.num_of_int 1
  else match tm with
    | Comb(Comb(Const("int_add",_), a), b) ->
        Num.add_num (BRIDGE_TERM_WEIGHT atom a) (BRIDGE_TERM_WEIGHT atom b)
    | Comb(Comb(Const("int_mul",_), a), b) ->
        (match BRIDGE_NUM_OF_COEF (rand a) with
         | Some k -> Num.mult_num k (BRIDGE_TERM_WEIGHT atom b)
         | None -> BRIDGE_TERM_WEIGHT atom b)
    | Comb(_, x) -> BRIDGE_TERM_WEIGHT atom x
    | Abs(_, x) -> BRIDGE_TERM_WEIGHT atom x
    | _ -> Num.num_of_int 0;;

let BRIDGE_VAL_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("val",_),_) -> true
    | _ -> false) tm;;

let BRIDGE_BITVAL_COEF_PAIRS tm =
  let prods = find_terms (fun t -> match t with
    | Comb(Comb(Const("int_mul",_), Comb(Const("int_of_num",_), n)),
           Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)))
        when is_numeral n -> true
    | _ -> false) tm in
  let bare = find_terms (fun t -> match t with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
    | _ -> false) tm in
  List.fold_right (fun t acc ->
    match BRIDGE_NUM_OF_COEF (rand(rand(rator t))) with
    | Some k -> (rand(rand(rand t)), k) :: acc
    | None -> acc) prods
   (List.map (fun t -> (rand(rand t), Num.num_of_int 1)) bare);;

let BRIDGE_MAX_COEF pairs =
  let better ((_,k) as a) ((_,k') as b) = if Num.le_num k k' then b else a in
  match pairs with [] -> None | h :: tl -> Some(List.fold_left better h tl);;

let BRIDGE_DECIDED_BITVAL asl b =
  List.exists (fun (_,th) -> concl th = b || concl th = mk_neg b) asl;;

(* [IX.70] `ASM_INT_ARITH_TAC' quantifies over *every* assumption.  The
   non-arithmetic ones (`nonoverlapping_modulo ...', which mentions `val z',
   and the bare branch booleans already consumed by the bitval step) are not
   needed and were measured to push the procedure into a stack overflow.
   Dropping an assumption can only strengthen the goal. *)
let BRIDGE_HAS_INT tm =
  List.exists (fun s -> match s with
    | Comb(Const("int_of_num",_),_) -> true
    | _ -> false) (find_terms (fun _ -> true) tm);;

let BRIDGE_DISCARD_IRRELEVANT_TAC : tactic =
  let irrelevant th =
    let t = concl th in
    t = `T` || not (BRIDGE_HAS_INT t) in
  fun (asl,w) ->
    ALL_TAC (List.filter (fun (_,th) -> not (irrelevant th)) asl, w);;

let BRIDGE_INT_REDUCE_TAC : tactic =
  fun g ->
    (RULE_ASSUM_TAC (CONV_RULE INT_REDUCE_CONV) THEN
     CONV_TAC INT_REDUCE_CONV) g;;

let BRIDGE_SPLIT_TOP_CARRY_TAC : tactic =
  fun (asl,w) ->
    let hyps = List.map (fun (_,th) -> concl th) asl in
    let atoms = setify (List.concat (List.map BRIDGE_VAL_ATOMS hyps)) in
    let maxabs x =
      List.fold_left (fun a t ->
        let k = BRIDGE_TERM_WEIGHT x t in if Num.le_num a k then k else a)
        (Num.num_of_int 0) hyps in
    let scored = List.map (fun x -> (x, maxabs x)) atoms in
    (match BRIDGE_MAX_COEF scored with
     | None -> ALL_TAC (asl,w)
     | Some(msatom, _) ->
        let carriers = List.concat (List.map (fun t ->
          if List.exists (fun s -> aconv s msatom) (BRIDGE_VAL_ATOMS t)
          then BRIDGE_BITVAL_COEF_PAIRS t else []) hyps) in
        let carriers = List.filter
          (fun (b,_) -> not (BRIDGE_DECIDED_BITVAL asl b)) carriers in
        (match BRIDGE_MAX_COEF carriers with
         | None -> ALL_TAC (asl,w)
         | Some(b, _) ->
             (ASM_CASES_TAC b THENL
               [BRIDGE_DECIDE_BITVALS_TAC THEN BRIDGE_INT_REDUCE_TAC THEN ALL_TAC;
                BRIDGE_DECIDE_BITVALS_TAC THEN BRIDGE_INT_REDUCE_TAC THEN ALL_TAC]) (asl,w)));;

(* The linear decision procedure sees `&(val w)' and `&(bitval b)' as atoms of
   unknown sign.  They are not: a `val' is in [0, 2^dimindex) and a `bitval' is
   0 or 1.  The WIP supplied only the lower bound of `val' and the two bitval
   bounds; without `val w < 2^dimindex' the carries of the accumulator chain
   are not pinned, and the overflow branches of the add cannot be refuted
   (measured: `linear_ineqs: no contradiction'). *)
let BRIDGE_INT_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
    | _ -> false) tm;;

let BRIDGE_INT_LE a b = mk_comb(mk_comb(`(<=):int->int->bool`, a), b);;
let BRIDGE_INT_LT a b = mk_comb(mk_comb(`(<):int->int->bool`, a), b);;

let BRIDGE_BOUND_NONNEG t =
  prove(BRIDGE_INT_LE `(&0):int` t,
        REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC);;

let BRIDGE_BOUND_BITVAL_HI t =
  prove(BRIDGE_INT_LE t `(&1):int`,
        REWRITE_TAC[INT_OF_NUM_LE] THEN REWRITE_TAC[bitval] THEN
        TRY COND_CASES_TAC THEN ARITH_TAC);;

(* &(val w) < &2 pow dimindex at the width `w' actually has: the library's
   INT_VAL_BOUND, instantiated and reduced to a numeral (dimindex(:64) left
   unreduced makes the atom opaque to the integer procedure). *)
let BRIDGE_BOUND_VAL_HI w =
  let bits = bridge_word_width (type_of w) in
  CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC INT_REDUCE_CONV)
    (ISPEC w (INST_TYPE [bridge_finty bits, `:N`] INT_VAL_BOUND));;

let BRIDGE_ATOM_BOUNDS_TAC : tactic =
  fun (asl,w) ->
    let atoms = setify
      (BRIDGE_INT_ATOMS w @
       List.concat (map (fun (_,th) -> BRIDGE_INT_ATOMS (concl th)) asl)) in
    let facts = List.fold_right (fun t acc ->
      match t with
      | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
          BRIDGE_BOUND_BITVAL_HI t :: BRIDGE_BOUND_NONNEG t :: acc
      | Comb(Const("int_of_num",_), Comb(Const("val",_),w0)) ->
          BRIDGE_BOUND_VAL_HI w0 :: BRIDGE_BOUND_NONNEG t :: acc
      | _ -> acc) atoms [] in
    if facts = [] then ALL_TAC (asl,w)
    else (MP_TAC (end_itlist CONJ facts) THEN STRIP_TAC) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 6c.2b The top-bit mask (IX.83).                                           *)
(*                                                                           *)
(* `sub_p25519' and `neg_p25519' end with `AND x (2 EXP 255 - 1)' at the word *)
(* level, which is `val(word_and x (word(2^(w-1)-1)))'.  As an integer atom  *)
(* that is `val x MOD 2^(w-1)', and the linear prover has no MOD: the       *)
(* aggregate close cannot relate it to `val x'.  It does not have to: for a  *)
(* `w'-bit word `val x < 2^w = 2 * 2^(w-1)', so the top bit is either clear *)
(* (the truncated value is `val x') or set (it is `val x - 2^(w-1)').  Both  *)
(* directions are proved from `VAL_WORD_AND_MASK_WORD' and `MOD_CASES'; the  *)
(* tactic below case-splits on `val x < 2^(w-1)' and assumes the matching    *)
(* *equation*, not a disjunction: an added disjunction would be re-found by  *)
(* `BRIDGE_SPLIT_INT_DISJ_TAC' (which leaves the hypothesis in place) and    *)
(* split forever.  Nothing here names a curve or an instruction.             *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_EXP_STEP = prove
 (`!k:num. 2 EXP (k + 1) = 2 * 2 EXP k`,
  GEN_TAC THEN REWRITE_TAC[EXP_ADD; EXP_1; MULT_AC]);;

let BRIDGE_VAL_TOP_MASK_BOUND = prove
 (`!(x:N word). val x < 2 * 2 EXP (dimindex(:N) - 1)`,
  GEN_TAC THEN REWRITE_TAC[GSYM BRIDGE_EXP_STEP] THEN
  SUBGOAL_THEN `1 <= dimindex(:N)` ASSUME_TAC THENL
   [REWRITE_TAC[DIMINDEX_GE_1]; ALL_TAC] THEN
  SUBGOAL_THEN `dimindex(:N) - 1 + 1 = dimindex(:N)` SUBST1_TAC THENL
   [ASM_ARITH_TAC; REWRITE_TAC[VAL_BOUND]]);;

let BRIDGE_AND_TOP_MASK_LOW = prove
 (`!(x:N word).
     val x < 2 EXP (dimindex(:N) - 1)
     ==> int_of_num(val(word_and x (word(2 EXP (dimindex(:N) - 1) - 1)))) =
         int_of_num(val x)`,
  REPEAT STRIP_TAC THEN
  MP_TAC(ISPECL [`x:N word`; `dimindex(:N) - 1`] VAL_WORD_AND_MASK_WORD) THEN
  DISCH_THEN SUBST1_TAC THEN
  AP_TERM_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]);;

let BRIDGE_AND_TOP_MASK_HIGH = prove
 (`!(x:N word).
     ~(val x < 2 EXP (dimindex(:N) - 1))
     ==> int_of_num(val(word_and x (word(2 EXP (dimindex(:N) - 1) - 1)))) +
         int_of_num(2 EXP (dimindex(:N) - 1)) = int_of_num(val x)`,
  REPEAT STRIP_TAC THEN
  MP_TAC(ISPECL [`x:N word`; `dimindex(:N) - 1`] VAL_WORD_AND_MASK_WORD) THEN
  DISCH_THEN SUBST1_TAC THEN
  REWRITE_TAC[INT_OF_NUM_ADD] THEN AP_TERM_TAC THEN
  MP_TAC(ISPECL [`val(x:N word)`; `2 EXP (dimindex(:N) - 1)`] MOD_CASES) THEN
  REWRITE_TAC[BRIDGE_VAL_TOP_MASK_BOUND] THEN
  DISCH_THEN SUBST1_TAC THEN
  ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC);;

(* the `val(word_and x (word m))' atom and its argument, when the numeral    *)
(* mask is the low `w-1' bits of a `w'-bit word.  Any other mask is left     *)
(* alone (it is not a top-bit truncation).                                   *)
let bridge_top_mask_atom t =
  match t with
  | Comb((Const("val",_) as v), Comb(Comb(Const("word_and",_), x),
                                      Comb(Const("word",_), n)))
    when is_numeral n ->
      (try
         let bits = bridge_word_width (type_of x) in
         let rec pow2 k = if k <= 0 then num_1
           else Num.mult_num (Num.num_of_int 2) (pow2 (k - 1)) in
         let mask = Num.sub_num (pow2 (bits - 1)) num_1 in
         if bits >= 1 && Num.eq_num (dest_numeral n) mask
         then Some (t, v, x) else None
       with _ -> None)
  | _ -> None;;

let bridge_mask_atoms tm =
  List.fold_left (fun acc u ->
      match bridge_top_mask_atom u with
      | Some (t,v,x) when not (List.exists (fun (_,_,y) -> aconv x y) acc) ->
          acc @ [(t,v,x)]
      | _ -> acc) [] (find_terms (fun _ -> true) tm);;

let bridge_has_top_mask tm =
  bridge_mask_atoms tm <> [];;

(* case-split the top bit of every masked limb and assume the equation it    *)
(* determines, so the linear close sees `val(mask)' as an affine function of *)
(* `val x' in each branch.                                                    *)
let BRIDGE_AND_MASK_FACTS_TAC : tactic =
  fun (asl,w) ->
    let atoms =
      List.fold_left (fun acc tm ->
          List.fold_left (fun a (t,v,x) ->
              if List.exists (fun (_,_,y) -> aconv x y) a then a
              else a @ [(t,v,x)])
            acc (bridge_mask_atoms tm))
        [] (w :: List.map (fun (_,th) -> concl th) asl) in
    bridge_slice_note "MASK atoms=%d [%s]" (List.length atoms)
      (String.concat "," (List.map (fun (_,_,x) -> string_of_term x) atoms));
    let one (mt,v,x) : tactic =
      let bits = bridge_word_width (type_of x) in
      let rec pow2 k = if k <= 0 then num_1
        else Num.mult_num (Num.num_of_int 2) (pow2 (k - 1)) in
      let top = pow2 (bits - 1) in
      let topn = mk_numeral top in
      let y = mk_comb(v, x) in
      let iy = mk_comb(`int_of_num:num->int`, y)
      and im = mk_comb(`int_of_num:num->int`, mt)
      and ie = mk_comb(`int_of_num:num->int`, topn) in
      let cond = mk_comb(mk_comb(`(<):num->num->bool`, y), topn) in
      let cond_int = mk_comb(mk_comb(`(<):int->int->bool`, iy), ie) in
      let cond_int_ge = mk_comb(mk_comb(`(<=):int->int->bool`, ie), iy) in
      let low = CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)
                  (ISPEC x (INST_TYPE [bridge_finty bits, `:N`] BRIDGE_AND_TOP_MASK_LOW))
      and high = CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)
                  (ISPEC x (INST_TYPE [bridge_finty bits, `:N`] BRIDGE_AND_TOP_MASK_HIGH)) in
      (* the boolean case becomes an *integer* bound as well, so the close can
         bound the written word by `2^(w-1)' in the low case and `2^(w-1)'
         from below in the high case. *)
      ASM_CASES_TAC cond THENL
       [SUBGOAL_THEN cond_int ASSUME_TAC THENL
         [REWRITE_TAC[INT_OF_NUM_LT] THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC] THEN
        SUBGOAL_THEN (mk_eq(im, iy)) ASSUME_TAC THENL
         [MATCH_MP_TAC low THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC];
        SUBGOAL_THEN cond_int_ge ASSUME_TAC THENL
         [REWRITE_TAC[INT_OF_NUM_LE] THEN
          MATCH_MP_TAC(ARITH_RULE `~(a:num < b) ==> b <= a`) THEN
          FIRST_ASSUM ACCEPT_TAC; ALL_TAC] THEN
        SUBGOAL_THEN (mk_eq(mk_binop `(+):int->int->int` im ie, iy)) ASSUME_TAC THENL
         [MATCH_MP_TAC high THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC]] in
    EVERY (List.map one atoms) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 6c. The oracle close (IX.78).                                             *)
(*                                                                           *)
(* IX.70 handed the whole residue to `ASM_INT_ARITH_TAC' and it exhausted the   *)
(* stack.  The receipt isolated the reason: the procedure is a *rational*     *)
(* linear prover, the accumulator carries are integers bounded by 0 and 1,    *)
(* and nothing in the 60-hypothesis encoding lets it use that.  The human     *)
(* s2n-bignum proof does three things instead (see                            *)
(* `.bench/human-baseline/arm/proofs/bignum_add_p25519.ml'): it identifies    *)
(* the top carry as a *flag* over the specification's own comparison         *)
(* (`FLAG_FROM_CARRY_LE'), it collapses the limb equations with a            *)
(* carry-conservation rule (`GEN_DECARRY_RULE'), and only then calls a        *)
(* linear prover.                                                            *)
(*                                                                           *)
(* This section does the same, without naming a curve, a width or a limb      *)
(* count:                                                                    *)
(*                                                                           *)
(*   1. Linearise every integer hypothesis into an exact rational form        *)
(*      `sum (k_i * atom_i) + c = 0' (or `<=`/`<`), atoms being the opaque     *)
(*      terms `&(val w)' and `&(bitval b)'.  Anything non-linear is dropped.  *)
(*   2. Eliminate the atoms that do *not* occur in the goal, by exact          *)
(*      Gauss-Jordan.  What is left are the *aggregate* identities -- the      *)
(*      carry-conservation lemmas of `XV.E1' for this instance -- and the      *)
(*      definitions of the eliminated atoms in terms of the goal's atoms.      *)
(*      The elimination multiplies rows by each other's pivot coefficient, so  *)
(*      every coefficient stays an integer: no division is introduced.         *)
(*   3. The oracle: for each carry atom that survives, ask the *linear          *)
(*      relaxation* (the same rational procedure `INT_ARITH' runs, but on the   *)
(*      reduced system and only the hypotheses whose atoms it mentions) for a   *)
(*      pinning value `c = 0' or `c = 1'.  A success is the solver's decision    *)
(*      and yields the *proof* of the fact, so nothing is asserted.  A failure  *)
(*      is reported as `undetermined' and the close simply proceeds without it. *)
(*      The decision is per theorem: it is read from this goal's terms, its     *)
(*      bounds and this system's elimination, never from a per-class template.  *)
(*   4. Hand the residual -- the aggregate rows, the emitted facts and the      *)
(*      integer hypotheses -- to the linear prover.  The system it now sees has *)
(*      two or three equations, not sixty.                                     *)
(*                                                                           *)
(* The old route (`BRIDGE_SPLIT_TOP_CARRY_TAC' + `ASM_INT_ARITH_TAC') is kept   *)
(* below and is no longer called; it is the IX.70 attempt, recorded in          *)
(* `research/receipts/ix70-algebraic-close.md'.                                *)
(* ------------------------------------------------------------------------- *)

let bridge_int_add_tm = `(+):int->int->int`
and bridge_int_mul_tm = `(*):int->int->int`
and bridge_int_neg_tm = `(--):int->int`
and bridge_int_of_num_tm = `int_of_num:num->int`;;

(* an integer literal, negative ones as `-- &|k|' *)
let bridge_int_lit k =
  let m = mk_comb(bridge_int_of_num_tm, mk_numeral (Num.abs_num k)) in
  if Num.lt_num k num_0 then mk_comb(bridge_int_neg_tm, m) else m;;

(* ------------------------------------------------------------------------- *)
(* 6c.1 Sparse exact rational linear forms.                                   *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_coeff t xs =
  try snd (List.find (fun (u,_) -> aconv u t) xs) with Not_found -> num_0;;

(* the coefficient of an atom in a form (a form is `(sparse, constant)') *)
let bridge_lf_coeff_in t (xs,_) = bridge_lf_coeff t xs;;

let rec bridge_lf_addc xs t k =
  match xs with
  | [] -> if Num.eq_num k num_0 then [] else [(t,k)]
  | (u,k0)::rest ->
      if aconv u t then
        (let k' = Num.add_num k0 k in
         if Num.eq_num k' num_0 then rest else (u,k')::rest)
      else (u,k0) :: bridge_lf_addc rest t k;;

let bridge_lf_add (xs,c) (ys,d) =
  let xs' = List.fold_left (fun a (t,k) -> bridge_lf_addc a t k) xs ys in
  (xs', Num.add_num c d);;

let bridge_lf_scale k (xs,c) =
  if Num.eq_num k num_0 then ([], num_0)
  else (List.map (fun (t,j) -> (t, Num.mult_num k j)) xs, Num.mult_num k c);;

let bridge_lf_neg f = bridge_lf_scale (Num.minus_num num_1) f;;

let bridge_lf_vars (xs,_) = List.map fst xs;;

(* a numeral coefficient: `&k' is `int_of_num (&k)', and `-- &k' (the form  *)
(* `bridge_lf_term' emits for a negative coefficient) is its negation.  The   *)
(* negated-literal case is needed for the aggregate to be re-linearisable: the *)
(* canonical flat form spells `-3 * x' as `-- &3 * x', and a parser that only *)
(* knows `&k' would report the aggregate as non-linear.                    *)
let rec bridge_lf_num t =
  match t with
  | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
  | Comb(Const("int_neg",_), u) ->
      (match bridge_lf_num u with
       | Some k -> Some(Num.minus_num k)
       | None -> None)
  | _ -> None;;

let rec bridge_lf_of_term tm =
  match tm with
  | Comb(Comb(Const("int_add",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x y)
       | _ -> None)
  | Comb(Comb(Const("int_sub",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | Comb(Const("int_neg",_),a) ->
      (match bridge_lf_of_term a with Some x -> Some(bridge_lf_neg x) | None -> None)
  | Comb(Comb(Const("int_mul",_),a),b) ->
      (match bridge_lf_num a with
       | Some k -> (match bridge_lf_of_term b with
                    | Some y -> Some(bridge_lf_scale k y) | None -> None)
       | None ->
           (match bridge_lf_num b with
            | Some k -> (match bridge_lf_of_term a with
                         | Some x -> Some(bridge_lf_scale k x) | None -> None)
            | None -> None))
  | Comb(Const("int_of_num",_),n) when is_numeral n -> Some([], dest_numeral n)
  | _ -> Some(([(tm, num_1)], num_0));;

(* the row of an integer equation, `lhs - rhs = 0' *)
let bridge_lf_row_of_thm th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:int` then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None;;

(* the integer hypotheses, as (theorem, linear form >= 0 / > 0, strict) *)
let bridge_lf_ineqs asl =
  List.filter_map
    (fun (_,th) ->
      let t = concl th in
      if type_of t <> `:bool` then None else
      match t with
      | Comb(Comb(Const("int_le",_),a),b) ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some x, Some y -> Some(th, bridge_lf_add y (bridge_lf_neg x), false)
           | _ -> None)
      | Comb(Comb(Const("int_lt",_),a),b) ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some x, Some y -> Some(th, bridge_lf_add y (bridge_lf_neg x), true)
           | _ -> None)
      | _ -> None)
    asl;;

(* build `sum k_i * x_i' as one int term *)
let bridge_lf_term (xs,c) =
  let prods = List.map (fun (t,k) ->
      if Num.eq_num k num_1 then t
      else mk_binop bridge_int_mul_tm (bridge_int_lit k) t) xs in
  let all = if Num.eq_num c num_0 then prods else prods @ [bridge_int_lit c] in
  match all with
  | [] -> bridge_int_lit num_0
  | t::ts -> List.fold_left (fun a b -> mk_binop bridge_int_add_tm a b) t ts;;

(* the equation `sum k_i * x_i + c = 0' in the shape `lhs = rhs' *)
let bridge_lf_eq (xs,c) =
  mk_eq(bridge_lf_term (xs, num_0), bridge_int_lit (Num.minus_num c));;

(* ------------------------------------------------------------------------- *)
(* 6c.2 Exact Gauss-Jordan over the integer hypotheses.                       *)
(*                                                                           *)
(* Rows are `(id, support, form)' with `form = 0'.  A variable is *internal*  *)
(* when it does not occur in the goal.  Internal variables are eliminated     *)
(* one at a time, from every row *and every definition already found*, so a   *)
(* definition is always expressed in the final free atoms.  The elimination   *)
(* is `k2 * row2 - k1 * row1', which keeps integer coefficients.              *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_in_goal keep t = List.exists (aconv t) keep;;

(* the carry atoms, first in the elimination order, so that each carry of a
   chain is a pivot in its own definition *)
let bridge_is_bitval_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false;;

let bridge_prioritise_carries vars =
  let carries, others = List.partition bridge_is_bitval_atom vars in
  carries @ others;;

let bridge_internal_vars keep forms =
  let rec go acc = function
    | [] -> List.rev acc
    | (xs,_)::rest ->
        let acc' = List.fold_left (fun a (t,_) ->
            if List.exists (aconv t) a || bridge_lf_in_goal keep t then a
            else if bridge_is_bitval_atom t then a @ [t]
            else a) acc xs in
        go acc' rest in
  go [] forms;;

let rec bridge_eliminate_from v pivot psup rows =
  (* replace each row by `kv * row - k * pivot', carrying the pivot's support *)
  match rows with
  | [] -> []
  | (j,sup,f)::rest ->
      let k = bridge_lf_coeff_in v f in
      let f' = if Num.eq_num k num_0 then f
               else bridge_lf_add (bridge_lf_scale (bridge_lf_coeff_in v pivot) f)
                      (bridge_lf_neg (bridge_lf_scale k pivot)) in
      let sup' = if Num.eq_num k num_0 then sup else sup @ psup in
      (j,sup',f') :: bridge_eliminate_from v pivot psup rest;;

let bridge_gauss_jordan keep rows =
  let vars = bridge_prioritise_carries
               (bridge_internal_vars keep (List.map (fun (_,_,f) -> f) rows)) in
  (* eliminate the new pivot `v' from an older definition, keeping integers *)
  let elim_def v psup pivot (w,dsup,f) =
    let kv = bridge_lf_coeff_in v pivot
    and k = bridge_lf_coeff_in v f in
    if Num.eq_num k num_0 then (w,dsup,f)
    else (w, dsup @ psup,
          bridge_lf_add (bridge_lf_scale kv f)
            (bridge_lf_neg (bridge_lf_scale k pivot))) in
  let rec loop vars rows defs =
    match vars with
    | [] -> (List.rev defs, rows)
    | v::vs ->
        (match List.find_opt
                 (fun (_,_,f) -> not (Num.eq_num (bridge_lf_coeff_in v f) num_0))
                 rows with
         | None -> loop vs rows defs
         | Some (i,sup,f) ->
             let others = List.filter (fun (j,_,_) -> j <> i) rows in
             let others = bridge_eliminate_from v f sup others in
             let defs' = List.map (elim_def v sup f) defs in
             loop vs others ((v, sup, f) :: defs'))
  in loop vars rows [];;

(* ------------------------------------------------------------------------- *)
(* 6c.3a The interval relaxation.                                            *)
(*                                                                           *)
(* `INT_ARITH' on a *false* bound is expensive (it searches for a            *)
(* contradiction that is not there: measured Stack_overflow after ~18 s on   *)
(* `carry_s3 < 1', and one 12 G cap firing in the third bridge of           *)
(* arm/add_p25519).  So the oracle does not ask the procedure whether a       *)
(* value holds; it *computes* the rational interval first, with exact        *)
(* arithmetic, and asks only for the bounds it already knows are true.       *)
(*                                                                           *)
(* The engine is interval arithmetic over the linear forms, with one          *)
(* relational hypothesis used per bound.  That is what is needed: the top    *)
(* carry of an add is bounded by `M + N < B^n', a fact about a *sum* of      *)
(* atoms, not by any single atom's bound.                                    *)
(* ------------------------------------------------------------------------- *)

(* Bounds are (value, strict), meaning `x > value' when strict and
   `x >= value' otherwise.  `None' has *two* meanings and they must not be
   confused (XIX.A):

   - in a *join* of constraints on the same quantity it means "no constraint"
     (=-inf for a lower bound, =+inf for an upper bound), which is the identity
     of max/min;
   - for a *sum* it means "unknown", and it must propagate.  `0 <= x <= 3' and
     an unbounded y must give an unbounded x+y, never a coincidental 0.

   No variant type: this file is also read by camlp5r.  The block below is
   extracted verbatim by tests/interval_engine_selftest.sh and checked against
   brute-force enumeration. *)
(* BEGIN BRIDGE_INTERVAL_STANDALONE *)
(* Join of two constraints on the *same* quantity: max of lower bounds, min of
   upper bounds.  Used only by bridge_direct_bounds (two hypotheses about one
   atom) and bridge_hi (two derivations of an upper bound for one form). *)
let bridge_bound_join_lo a b =
  match a,b with
  | None, x | x, None -> x
  | Some(v1,s1), Some(v2,s2) ->
      if Num.lt_num v1 v2 then Some(v1,s1)
      else if Num.lt_num v2 v1 then Some(v2,s2)
      else Some(v1, s1 || s2);;

let bridge_bound_join_hi a b =
  match a,b with
  | None, x | x, None -> x
  | Some(v1,s1), Some(v2,s2) ->
      if Num.lt_num v2 v1 then Some(v1,s1)
      else if Num.lt_num v1 v2 then Some(v2,s2)
      else Some(v1, s1 || s2);;

(* Addition of bounds for a *sum*: x in A and y in B give x+y in A+B, so the
   endpoints add and the strictness is inherited (x > a and y > b give
   x+y > a+b).  A missing endpoint is *unknown* and stays unknown: dropping it
   would treat an unbounded summand as 0. *)
let bridge_bound_add_lo a b =
  match a,b with
  | None, _ | _, None -> None
  | Some(v1,s1), Some(v2,s2) -> Some(Num.add_num v1 v2, s1 || s2);;

let bridge_bound_add_hi a b =
  match a,b with
  | None, _ | _, None -> None
  | Some(v1,s1), Some(v2,s2) -> Some(Num.add_num v1 v2, s1 || s2);;

(* contribution of one atom with coefficient k to (lo,hi): k*x is increasing
   for k > 0, decreasing for k < 0 (the two endpoints swap), and the zero
   contribution for k = 0 is the exact point 0, whatever the atom's bounds. *)
let bridge_bound_contrib k (l,h) =
  let scale b = match b with
    | None -> None
    | Some(v,s) -> Some(Num.mult_num k v, s) in
  if Num.eq_num k num_0 then (Some(num_0,false), Some(num_0,false))
  else if Num.lt_num num_0 k then (scale l, scale h)
  else (scale h, scale l);;

(* bounds of a sum of scaled atoms plus a constant.  This is *addition* at
   every step, not a join; `lookup' supplies the one-atom table. *)
let bridge_bounds_of_terms lookup c terms =
  List.fold_left (fun (lo,hi) (t,k) ->
      let (cl,ch) = bridge_bound_contrib k (lookup t) in
      (bridge_bound_add_lo lo cl, bridge_bound_add_hi hi ch))
    ((Some (c,false)), (Some (c,false))) terms;;
(* END BRIDGE_INTERVAL_STANDALONE *)

(* direct one-atom bounds from the hypotheses: a form with one variable and a
   constant is a lower bound when its coefficient is positive, an upper bound
   when it is negative.  Two hypotheses about the *same* atom are two
   constraints on one quantity, so this is a join (max lower, min upper), and
   `None' here means "this hypothesis gives no bound", the join identity. *)
let bridge_direct_bounds ineqs =
  let add tbl t lo hi =
    let (lo0,hi0) = try List.assoc t tbl with Not_found -> (None,None) in
    (t,(bridge_bound_join_lo lo0 lo, bridge_bound_join_hi hi0 hi))
    :: List.remove_assoc t tbl in
  List.fold_left (fun tbl (_,(xs,c),strict) ->
      match xs with
      | [(x,k)] ->
          let v = (Num.div_num (Num.minus_num c) k, strict) in
          if Num.lt_num num_0 k then add tbl x (Some v) None
          else add tbl x None (Some v)
      | _ -> tbl) [] ineqs;;

let bridge_lookup_bound tbl t =
  try List.assoc t tbl with Not_found -> (None,None);;

(* bounds of a linear form from the one-atom table.  The form is a *sum*, so
   the scaled contributions are added (bridge_bounds_of_terms); the join is
   only used for the relational bound in bridge_hi. *)
let bridge_form_bounds tbl (xs,c) =
  bridge_bounds_of_terms (bridge_lookup_bound tbl) c xs;;

(* upper bound of a form, using one relational hypothesis; `None' if none
   applies.  `t = alpha * f + rest' where `f' shares a proportional part. *)
let bridge_rel_hi tbl ineqs t =
  let (txs,_) = t in
  let try_one (_,(fxs,fc),strict) =
    let shared = List.filter (fun (x,_) ->
        List.exists (fun (y,_) -> aconv x y) txs) fxs in
    match shared with
    | [] -> None
    | (x0,_)::_ ->
        let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
        if Num.eq_num kf num_0 then None else
        let alpha = Num.div_num k0 kf in
        let prop = List.for_all (fun (x,_) ->
            Num.eq_num (bridge_lf_coeff x txs)
                       (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
        if not prop || not (Num.lt_num alpha num_0) then None else
        let f = (fxs,fc) in
        let rest = bridge_lf_add t (bridge_lf_neg (bridge_lf_scale alpha f)) in
        let (_,hi) = bridge_form_bounds tbl rest in
        (match hi with
         | Some(v,s) ->
             (* alpha < 0 and f > 0 (or >= 0): alpha*f < 0 (strict if f strict) *)
             if strict then Some (v,true) else Some (v,s)
         | None -> None) in
  List.fold_left (fun acc ineq ->
      match acc with
      | Some _ -> acc
      | None -> try_one ineq) None ineqs;;

(* two independent derivations of an *upper* bound for the same form; the
   tighter one wins, so this is a join (min), and `None' is +inf. *)
let bridge_hi tbl ineqs t =
  let (_,hi) = bridge_form_bounds tbl t in
  match bridge_rel_hi tbl ineqs t with
  | None -> hi
  | Some h -> bridge_bound_join_hi hi (Some h);;

let bridge_lo_of_neg tbl ineqs t = 
  match bridge_hi tbl ineqs (bridge_lf_neg t) with
  | Some(v,s) -> Some(Num.minus_num v, s)
  | None -> None;;

(*                                                                           *)
(* The *linear relaxation* of the system is the equations plus the interval   *)
(* bounds read as rationals; the procedure that decides its consequences is   *)
(* the same one `INT_ARITH' uses.  It is consulted only on a *reduced*        *)
(* system (the definition of the atom, and the hypotheses all of whose atoms  *)
(* occur in that definition), so a negative answer is cheap and cannot        *)
(* wander into the 60-hypothesis search that exhausted the stack under       *)
(* IX.70.                                                                     *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_atoms form = List.map fst (fst form);;

let bridge_atom_in atoms u = List.exists (aconv u) atoms;;

(* the hypotheses whose atoms are all among `atoms' *)
let bridge_cone atoms ineqs =
  List.filter (fun (_,f,_) -> List.for_all (bridge_atom_in atoms) (bridge_lf_vars f))
    ineqs;;

let bridge_mk_imps sups goal =
  itlist (fun a b -> mk_imp(a,b)) (List.map concl sups) goal;;

(* ------------------------------------------------------------------------- *)
(* 6c.1b Exact rational Farkas + Chvatal-Gomory linear certificate.          *)
(*                                                                           *)
(* The oracle close and the aggregate-fact phase used to hand a variable     *)
(* bundle of integer hypotheses (up to ~60 at a branch close and ~50 in the  *)
(* fact phase) to `INT_ARITH_TAC'.  Measured per-callsite costs in the       *)
(* published captures were ~56K-180K inferences per slim close and ~51K-    *)
(* 629K per aggregate fact.  The replacement below is the                 *)
(* same generic bounded certificate calculus already used by the CMUL and    *)
(* forward-Montgomery bridges (`cmr_linear_cert_prove`/`fwd_linear_cert_    *)
(* prove`): exact rational Phase-I simplex (Bland's rule, iteration budget), *)
(* bounded Chvatal-Gomory rounding cuts for integer infeasibility, exact    *)
(* denominator clearing, and replay with derived kernel rules only.  The     *)
(* parser normalises negated comparisons and conjunctions through derived    *)
(* rules (`INT_NOT_LE`, `INT_NOT_LT`, `NOT_CLAUSES`, NOT_OR introduction),   *)
(* ignores non-linear hypotheses (sound weakening), and fails closed above  *)
(* the assumption guard with no fallback to general search.  No task,        *)
(* register, modulus or atom literal occurs below.                          *)
(* ------------------------------------------------------------------------- *)
(* BEGIN BRIDGE_LC_STANDALONE *)

let blc_eq_scale th k =
  if Num.eq_num k num_1 then th
  else if Num.eq_num k (Num.minus_num num_1) then SYM th
  else if Num.lt_num k num_0 then
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit (Num.minus_num k))) (SYM th)
  else
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th;;

let blc_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2);;

let blc_int_arith_guard_limit = 8;;

let blc_pos_le k = ISPEC (mk_numeral k) INT_POS;;

(* T11.143.1 measurement instrumentation.  Default-off and deterministic:
   enabled only by TEKMERION_BLC_STATS=1 (or directly by a test).  Every
   counter update is gated, so production runs do no extra arithmetic. *)
let blc_stat_enabled =
  ref (try Sys.getenv "TEKMERION_BLC_STATS" = "1" with Not_found -> false);;
let blc_stat_lp_calls = ref 0;;
let blc_stat_lp_ok = ref 0;;
let blc_stat_lp_fail = ref 0;;
let blc_stat_lp_seconds = ref 0.0;;
let blc_stat_reset () =
  blc_stat_lp_calls := 0; blc_stat_lp_ok := 0;
  blc_stat_lp_fail := 0; blc_stat_lp_seconds := 0.0;;
let blc_stat_add_elapsed t0 =
  if !blc_stat_enabled then
    blc_stat_lp_seconds := !blc_stat_lp_seconds +. (Sys.time () -. t0);;

(* ------------------------------------------------------------------------- *)
(* Failed-proof transient heap reclaim (T11.124.2).                          *)
(*                                                                           *)
(* A failed general INT_ARITH_TAC on a large closure leaves the transient   *)
(* search state unreachable in the major heap but uncollected: quick_stat    *)
(* still counts it as live and the next major GC cycle can be scheduled far *)
(* away, so a subsequent attempt stacks gigabytes (measured 21.5 GB at the   *)
(* old 46-assumption failure; a synthetic failed closure left 1.35 GB quick  *)
(* live that Gc.stat reclaimed to 0.039 GB, while the exception message was  *)
(* only 1,735 bytes).  The exception value, bridge memo tables, try_val      *)
(* arguments and probe instrumentation are not the holder.  On any failed    *)
(* certificate attempt, reclaim meaningful growth with a full major GC and   *)
(* bound the failure message.  Success paths do no GC work.                  *)
(* ------------------------------------------------------------------------- *)

let blc_failure_message_limit = 512;;

let blc_truncate_failure_message s =
  if String.length s <= blc_failure_message_limit then s
  else
    String.sub s 0 blc_failure_message_limit ^
      Printf.sprintf "...(truncated %d bytes)"
        (String.length s - blc_failure_message_limit);;

let blc_reclaim_growth_bytes = 32 * 1024 * 1024;;
let blc_reclaim_count = ref 0;;

let blc_reclaim_after_failure
    ?(threshold_bytes = blc_reclaim_growth_bytes) before_live_words =
  let after_live_words = (Gc.quick_stat ()).Gc.live_words in
  let word_bytes = Sys.word_size / 8 in
  if after_live_words > before_live_words &&
     (after_live_words - before_live_words) * word_bytes >= threshold_bytes
  then begin
    incr blc_reclaim_count;
    Gc.full_major ()
  end;;

let blc_guarded_int_arith label ths goal =
  let n = List.length ths in
  if n > blc_int_arith_guard_limit then
    failwith (Printf.sprintf
      "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"
      label n blc_int_arith_guard_limit)
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try prove(bridge_mk_imps ths goal, INT_ARITH_TAC)
    with Failure s ->
      blc_reclaim_after_failure before;
      failwith (blc_truncate_failure_message s)
  end;;

let BLC_NOT_NEG_GE = prove
 (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`,
  GEN_TAC THEN INT_ARITH_TAC);;

(* The single discrete integer step used by Chvatal-Gomory rounding:
   for integer `x` and `y`, `x < y + 1` already gives `x <= y`.  Derived
   from `INT_LT_DISCRETE` and addition cancellation; no new axiom. *)
let BLC_INT_LT_SUC_LE = prove
 (`!x y:int. x < y + &1 ==> x <= y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_LT_DISCRETE; INT_LE_RADD]);;

(* Content-addressed memo for closed polynomial identities.  Every entry is
   re-checked to have no hypotheses and exactly the requested conclusion. *)
let blc_intring_cache_max = 1024;;
let blc_intring_cache : (int, (term * thm) list) Hashtbl.t = Hashtbl.create 64;;
let blc_intring_cache_size = ref 0;;
let blc_intring_cache_reset () =
  Hashtbl.clear blc_intring_cache;
  blc_intring_cache_size := 0;;

let blc_prove_int_ring tm =
  let h = Hashtbl.hash_param 12 128 tm in
  let hit =
    match Hashtbl.find_opt blc_intring_cache h with
    | None -> None
    | Some entries ->
        List.find_opt (fun (t0, th) ->
            (t0 == tm || aconv t0 tm) && hyp th = [] &&
            (concl th == tm || aconv (concl th) tm)) entries in
  match hit with
  | Some (_, th) -> th
  | None ->
      let th = prove(tm, CONV_TAC INT_RING) in
      if hyp th = [] && aconv (concl th) tm then begin
        if !blc_intring_cache_size >= blc_intring_cache_max then
          blc_intring_cache_reset ();
        let entries =
          match Hashtbl.find_opt blc_intring_cache h with
          | Some e -> e | None -> [] in
        Hashtbl.replace blc_intring_cache h ((tm, th) :: entries);
        incr blc_intring_cache_size
      end;
      th;;

let blc_cert_lcm a b =
  if Num.eq_num a num_0 || Num.eq_num b num_0 then num_0
  else Num.div_num (Num.mult_num a b) (gcd_num a b);;

(* Exact rational Phase-I simplex for `A z = b, z >= 0', with Bland's rule.   *)
(* Returns the feasible nonnegative solution or `None' (infeasible).        *)
let blc_cert_lp_feasible matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith "BLC_CERT: simplex matrix/rhs row mismatch";
  if m = 0 then Some (Array.make ncols num_0) else begin
    let total = ncols + m in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) num_0 in
      let neg = Num.lt_num rhs.(i) num_0 in
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- num_1;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total num_0 in
    for j = 0 to ncols - 1 do
      let s = ref num_0 in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = 20000 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        (* Most negative reduced cost, ties to the lowest column index. *)
        let best = ref num_0 in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        (* Bland's rule guarantees termination on degenerate tails. *)
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) num_0 then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith "BLC_CERT: simplex iteration budget exceeded";
        let e = !enter in
        let leave = ref (-1) and best = ref num_0 in
        for i = 0 to m - 1 do
          let c = tab.(i).(e) in
          if Num.lt_num num_0 c then begin
            let theta = Num.div_num tab.(i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
              best := theta; leave := i
            end
          end
        done;
        if !leave < 0 then
          failwith "BLC_CERT: simplex ratio-test failure";
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          if not (Num.eq_num tab.(l).(q) num_0) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) num_0) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac num_0) then
              List.iter (fun q ->
                  tab.(i).(q) <-
                    Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac num_0) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    let value = ref num_0 in
    for i = 0 to m - 1 do
      if basis.(i) >= ncols then value := Num.add_num !value tab.(i).(total)
    done;
    if not (Num.eq_num !value num_0) then (
      None) else begin
      let z = Array.make ncols num_0 in
      for i = 0 to m - 1 do
        if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) num_0 then
          failwith "BLC_CERT: negative solution entry"
      done;
      for i = 0 to m - 1 do
        let s = ref num_0 in
        for j = 0 to ncols - 1 do
          let a = matrix.(i).(j) in
          if not (Num.eq_num a num_0) && not (Num.eq_num z.(j) num_0) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(i)) then
          failwith "BLC_CERT: simplex primal replay mismatch"
      done;
      Some z
    end
  end;;

(* Decompose one integer hypothesis into primitive linear constraints.  Each
   constraint carries a thunk that derives its primitive theorem from the
   assumed original hypothesis, so negation and conjunction normalisation is
   proved with derived rules and the final `DISCH' still removes the original
   hypothesis term.  Non-linear or non-arithmetic hypotheses are ignored
   (sound weakening); a positive disjunction cannot be split linearly. *)
let blc_not_or_left th a b =
  let f = MP (NOT_ELIM th) (DISJ1 (ASSUME a) b) in
  NOT_INTRO (DISCH a f);;

let blc_not_or_right th a b =
  let f = MP (NOT_ELIM th) (DISJ2 a (ASSUME b)) in
  NOT_INTRO (DISCH b f);;

let blc_cert_lf_le_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb -> Some (bridge_lf_add fb (bridge_lf_neg fa))
  | _ -> None;;

let blc_cert_lf_lt_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb ->
      Some (bridge_lf_add (bridge_lf_add fb (bridge_lf_neg fa))
                          ([], Num.minus_num num_1))
  | _ -> None;;

let blc_cert_lf_eq_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb -> Some (bridge_lf_add fa (bridge_lf_neg fb))
  | _ -> None;;

let blc_cert_hyps hyps_terms =
  let eqs = ref [] and ineqs = ref [] in
  let add_ineq kind a b f mk =
    ineqs := (kind, a, b, f, mk) :: !ineqs in
  let add_eq l r f mk =
    eqs := (l, r, f, mk) :: !eqs in
  let rec parse tm mk =
    match tm with
    | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_le_of a b with
         | Some f -> add_ineq 0 a b f mk
         | None -> ())
    | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_lt_of a b with
         | Some f -> add_ineq 1 a b f mk
         | None -> ())
    | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_eq_of a b with
         | Some f -> add_eq a b f mk
         | None -> ())
    | Comb(Const("~",_), q) ->
        (match q with
         | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
             (match blc_cert_lf_lt_of b a with
              | Some f ->
                  add_ineq 1 b a f
                    (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LE) (mk ()))
              | None -> ())
         | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
             (match blc_cert_lf_le_of b a with
              | Some f ->
                  add_ineq 0 b a f
                    (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LT) (mk ()))
              | None -> ())
         | Comb(Comb(Const("\\/",_),x),y) ->
             parse (mk_neg x) (fun () -> blc_not_or_left (mk ()) x y);
             parse (mk_neg y) (fun () -> blc_not_or_right (mk ()) x y)
         | Comb(Const("~",_), u) ->
             parse u (fun () ->
                 EQ_MP (SPEC u (CONJUNCT1 NOT_CLAUSES)) (mk ()))
         | _ -> ())
    | Comb(Comb(Const("/\\",_),a),b) ->
        let h = mk () in
        parse a (fun () -> CONJUNCT1 h);
        parse b (fun () -> CONJUNCT2 h)
    | _ -> () in
  List.iter (fun tm -> parse tm (fun () -> ASSUME tm)) hyps_terms;
  (List.rev !eqs, List.rev !ineqs);;

let blc_cg_node_form (f,_,_,_) = f;;
let blc_cg_node_thunk (_,t,_,_) = t;;
let blc_cg_node_parents (_,_,p,_) = p;;
let blc_cg_node_div (_,_,_,d) = d;;

let blc_cert_form_eq (xs,c) (ys,d) =
  Num.eq_num c d &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t ys)) xs &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t xs)) ys;;

let blc_cert_nonneg hyps_terms g_tm =
  let zero_tm = bridge_int_lit num_0 in
  let one_tm = bridge_int_lit num_1 in
  let sub_tm = `(-):int->int->int` in
  let le_zero_tm = mk_comb(`(<=):int->int->bool`, zero_tm) in
  let (eqs, ineqs) = blc_cert_hyps hyps_terms in
  let g_form = match bridge_lf_of_term g_tm with
    | Some f -> f
    | None -> failwith "BLC_CERT: goal is not linear" in
  let n_form =
    bridge_lf_add (bridge_lf_scale (Num.minus_num num_1) g_form)
                  ([], Num.minus_num num_1) in
  let n_tm =
    mk_binop sub_tm (mk_comb(bridge_int_neg_tm, g_tm)) one_tm in
  let atoms =
    setify (List.concat (List.map bridge_lf_atoms
      (g_form :: List.map (fun (_,_,f,_) -> f) eqs
              @ List.map (fun (_,_,_,f,_) -> f) ineqs))) in
  let n_eq = List.length eqs and n_ineq = List.length ineqs in
  let eq_arr = Array.of_list eqs and ineq_arr = Array.of_list ineqs in
  let atoms_arr = Array.of_list atoms in
  let m_atoms = Array.length atoms_arr in
  let base_forms = Array.map (fun (_,_,_,f,_) -> f) ineq_arr in
  let nonneg_ineq_th kind a b th =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) th
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) th in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
    try
    let n_all_ineq = Array.length ineq_forms_arr in
    let total_col = 2 * n_eq + n_all_ineq in
    let ncols = total_col + 1 in
    let m = m_atoms + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols num_0) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms then bridge_lf_coeff atoms_arr.(r) (fst f)
        else snd f in
      for i = 0 to n_eq - 1 do
        let (_,_,f,_) = eq_arr.(i) in
        let c = coeff f in
        row.(i) <- c;
        row.(n_eq + i) <- Num.minus_num c
      done;
      for j = 0 to n_all_ineq - 1 do
        row.(2 * n_eq + j) <- coeff ineq_forms_arr.(j)
      done;
      row.(total_col) <- coeff n_form
    done;
    let rhs = Array.init m (fun r ->
      if r < m_atoms then num_0 else Num.minus_num num_1) in
    if !blc_stat_enabled then incr blc_stat_lp_calls;
    let lp_t0 = if !blc_stat_enabled then Sys.time () else 0.0 in
    let z =
      try
        let z = match blc_cert_lp_feasible matrix rhs ncols with
          | Some z -> z
          | None -> failwith "BLC_CERT_NOMATCH" in
        if !blc_stat_enabled then incr blc_stat_lp_ok;
        blc_stat_add_elapsed lp_t0;
        z
      with e ->
        if !blc_stat_enabled then incr blc_stat_lp_fail;
        blc_stat_add_elapsed lp_t0;
        raise e in
    let res = (z, total_col) in
    res
    with Failure s ->
      raise (Failure s) in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let z_and_col =
    try Some (solve_lp base_forms)
    with Failure s when s = "BLC_CERT_NOMATCH" -> None in
  let (z, total_col) =
    match z_and_col with
    | Some res -> res
    | None ->
        let dummy_node = (([], num_0), None, [], num_1) in
        let sources = ref [] in
        let add_source form thunk =
          sources := (form, thunk) :: !sources in
        Array.iter (fun (kind,a,b,f,mk) ->
            let th = mk () in
            add_source f (fun () -> nonneg_ineq_th kind a b th)) ineq_arr;
        Array.iter (fun (l,r,f,mk) ->
            add_source f (fun () ->
                let hle = MP (ISPECL [r; l] INT_EQ_IMP_LE)
                             (SYM (mk ())) in
                EQ_MP (SYM (ISPECL [l; r] INT_SUB_LE)) hle);
            add_source (bridge_lf_neg f) (fun () ->
                let hle = MP (ISPECL [l; r] INT_EQ_IMP_LE)
                             (mk ()) in
                EQ_MP (SYM (ISPECL [r; l] INT_SUB_LE)) hle)) eq_arr;
        add_source n_form (fun () -> ASSUME (BRIDGE_INT_LE zero_tm n_tm));
        let source_list = List.rev !sources in
        let base_count = List.length source_list in
        base_count_ref := base_count;
        let max_cuts = 64 and max_pairs = 512 and max_rounds = 3 in
        let cap = base_count + max_cuts + 1 in
        let nodes = Array.make cap dummy_node in
        List.iteri (fun i (form, thunk) ->
            nodes.(i) <- (form, Some thunk, [], num_1)) source_list;
        let node_count = ref base_count in
        let form_tbl : (int, ((term * Num.num) list * Num.num) list) Hashtbl.t =
          Hashtbl.create 256 in
        let form_hash f = Hashtbl.hash_param 8 64 f in
        let form_exists f =
          match Hashtbl.find_opt form_tbl (form_hash f) with
          | None -> false
          | Some entries ->
              List.exists (fun f0 -> blc_cert_form_eq f0 f) entries in
        let memo_form f =
          let h = form_hash f in
          let entries =
            match Hashtbl.find_opt form_tbl h with Some e -> e | None -> [] in
          Hashtbl.replace form_tbl h (f :: entries) in
        List.iter (fun (form, _) -> memo_form form) source_list;
        let add_cut_node f parents g =
          if !node_count >= base_count + max_cuts then false
          else if form_exists f then false
          else begin
            nodes.(!node_count) <- (f, None, parents, g);
            incr node_count;
            memo_form f;
            true
          end in
        let try_add_cut ids weights =
          if !node_count >= base_count + max_cuts then ()
          else begin
            let forms = List.map (fun i -> blc_cg_node_form nodes.(i)) ids in
            let comb = ref ([], num_0) in
            List.iter2 (fun form w ->
                comb := bridge_lf_add !comb (bridge_lf_scale w form))
              forms weights;
            let (xs,c) = !comb in
            if List.for_all (fun (_,k) -> Num.is_integer_num k) xs &&
               Num.is_integer_num c then begin
              let g = List.fold_left (fun acc (_,k) ->
                  let ak = Num.abs_num k in
                  if Num.eq_num ak num_0 then acc
                  else if Num.eq_num acc num_0 then ak
                  else gcd_num acc ak) num_0 xs in
              if Num.gt_num g num_1 then begin
                let q = Num.floor_num (Num.div_num c g) in
                let rem = Num.sub_num c (Num.mult_num g q) in
                if not (Num.eq_num rem num_0) &&
                   Num.le_num num_0 rem && Num.lt_num rem g then begin
                  let xs' = List.map (fun (a,k) ->
                      let kq = Num.div_num k g in
                      if not (Num.is_integer_num kq) then
                        failwith "BLC_CERT: non-integral CG coefficient";
                      (a, kq)) xs in
                  let parents = List.filter (fun (_,w) ->
                      not (Num.eq_num w num_0))
                      (List.combine ids weights) in
                  ignore (add_cut_node (xs', q) parents g)
                end
              end
            end
          end in
        for i = 0 to base_count - 1 do
          try_add_cut [i] [num_1]
        done;
        let pairs_checked = ref 0 in
        for _ = 1 to max_rounds do
          let before = !node_count in
          let i = ref 0 in
          while !i < before && !node_count < base_count + max_cuts &&
                !pairs_checked < max_pairs do
            let j = ref (!i + 1) in
            while !j < before && !node_count < base_count + max_cuts &&
                  !pairs_checked < max_pairs do
              let fi = blc_cg_node_form nodes.(!i)
              and fj = blc_cg_node_form nodes.(!j) in
              let share = List.exists (fun (a,_) ->
                  List.exists (fun (b,_) -> aconv a b) (fst fj)) (fst fi) in
              if share then begin
                incr pairs_checked;
                try_add_cut [!i; !j] [num_1; num_1]
              end;
              incr j
            done;
            incr i
          done
        done;
        let cuts_rev = ref [] in
        for i = base_count to !node_count - 1 do
          cuts_rev := blc_cg_node_form nodes.(i) :: !cuts_rev
        done;
        let cuts = List.rev !cuts_rev in
        cut_forms := cuts;
        if cuts = [] then failwith "BLC_CERT_NOMATCH";
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let res = solve_lp all_forms in
        let proof_cache = ref [] in
        let rec proof_of_node idx =
          try List.assoc idx !proof_cache with Not_found ->
            let node = nodes.(idx) in
            let th =
              match blc_cg_node_thunk node with
              | Some f -> f ()
              | None ->
                  let parents = blc_cg_node_parents node in
                  let pieces = List.map (fun (pi,w) ->
                      let hp = proof_of_node pi in
                      let p = rand (concl hp) in
                      if Num.eq_num w num_1 then (hp, p)
                      else
                        let hs = MP (ISPECL [bridge_int_lit w; p] INT_LE_MUL)
                                   (CONJ (blc_pos_le w) hp) in
                        (hs, rand (concl hs))) parents in
                  let (h_sum,s_tm) = match pieces with
                    | [] -> failwith "BLC_CERT: empty CG proof step"
                    | (h0,p0)::rest ->
                        List.fold_left (fun (h,p) (h2,p2) ->
                            let h' = MP (ISPECL [p; p2] INT_LE_ADD)
                                       (CONJ h h2) in
                            (h', rand (concl h'))) (h0,p0) rest in
                  let f_raw = List.fold_left (fun acc (pi,w) ->
                      bridge_lf_add acc
                        (bridge_lf_scale w (blc_cg_node_form nodes.(pi))))
                      ([], num_0) parents in
                  let f_raw_tm = bridge_lf_term f_raw in
                  let h_norm =
                    if aconv s_tm f_raw_tm then h_sum
                    else
                      let heq = prove(mk_eq(s_tm, f_raw_tm),
                                      CONV_TAC INT_RING) in
                      EQ_MP (AP_TERM le_zero_tm heq) h_sum in
                  let g = blc_cg_node_div node in
                  if Num.eq_num g num_1 then h_norm
                  else begin
                    let q_cut = snd (blc_cg_node_form node) in
                    let r = Num.sub_num (snd f_raw)
                        (Num.mult_num g q_cut) in
                    let target_tm = bridge_lf_term (blc_cg_node_form node) in
                    let gtm = bridge_int_lit g in
                    let prod_tm = mk_binop bridge_int_mul_tm gtm target_tm in
                    let rhs_term = mk_binop bridge_int_add_tm prod_tm
                        (bridge_int_lit r) in
                    let heq2 = prove(mk_eq(f_raw_tm, rhs_term),
                                     CONV_TAC INT_RING) in
                    let h_rw = EQ_MP (AP_TERM le_zero_tm heq2) h_norm in
                    let h_rpos = prove
                        (mk_binop `(<):int->int->bool` zero_tm gtm,
                         CONV_TAC INT_REDUCE_CONV) in

                    let h_rlt = prove
                        (mk_binop `(<):int->int->bool`
                           (bridge_int_lit r) gtm,
                         CONV_TAC INT_REDUCE_CONV) in
                    let h_lt0 = EQ_MP
                        (SYM (ISPECL [bridge_int_lit r; gtm; prod_tm]
                               INT_LT_RADD))
                        h_rlt in
                    let h_lt1 = CONV_RULE
                        (LAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt0 in
                    let h_lt2 = CONV_RULE
                        (RAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt1 in
                    let tp1 = mk_binop bridge_int_add_tm target_tm one_tm in
                    let b_tm = mk_binop bridge_int_mul_tm gtm tp1 in
                    let rhs_eq = prove
                        (mk_eq(mk_binop bridge_int_add_tm prod_tm gtm, b_tm),
                         CONV_TAC INT_RING) in
                    let h_lt_step = CONV_RULE
                        (RAND_CONV (REWR_CONV rhs_eq)) h_lt2 in
                    let h_posprod = MP
                        (ISPECL [zero_tm; rhs_term; b_tm] INT_LET_TRANS)
                        (CONJ h_rw h_lt_step) in
                    let iff = MP
                        (ISPECL [zero_tm; tp1; gtm] INT_LT_LMUL_EQ)
                        h_rpos in
                    let iff' = REWRITE_RULE[INT_MUL_RZERO] iff in
                    let h_lt_mul = EQ_MP iff' h_posprod in
                    MP (ISPECL [zero_tm; target_tm] BLC_INT_LT_SUC_LE)
                       h_lt_mul
                  end in
            proof_cache := (idx, th) :: !proof_cache;
            th in
        proof_of_node_opt := Some proof_of_node;
        res in
  let n_cut = List.length !cut_forms in
  let lam i = Num.sub_num z.(i) z.(n_eq + i) in
  let mu j = z.(2 * n_eq + j) in
  let mu_cut k = z.(2 * n_eq + n_ineq + k) in
  let nu = z.(total_col) in
  (* Exact rational replay of the certificate before any proof is built. *)
  let comb = ref ([], num_0) in
  for i = 0 to n_eq - 1 do
    let (_,_,f,_) = eq_arr.(i) in
    comb := bridge_lf_add !comb (bridge_lf_scale (lam i) f)
  done;
  for j = 0 to n_ineq - 1 do
    let (_,_,_,f,_) = ineq_arr.(j) in
    comb := bridge_lf_add !comb (bridge_lf_scale (mu j) f)
  done;
  List.iteri (fun k f ->
      comb := bridge_lf_add !comb (bridge_lf_scale (mu_cut k) f))
    !cut_forms;
  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
  if fst !comb <> [] ||
     not (Num.eq_num (snd !comb) (Num.minus_num num_1)) then
    failwith "BLC_CERT: rational certificate replay mismatch";
  let den_acc = ref num_1 in
  let add_den q =
    den_acc := blc_cert_lcm !den_acc
      (Num.abs_num (snd (numdom q))) in
  for i = 0 to n_eq - 1 do add_den (lam i) done;
  for j = 0 to n_ineq - 1 do add_den (mu j) done;
  for k = 0 to n_cut - 1 do add_den (mu_cut k) done;
  add_den nu;
  let D = !den_acc in
  if not (Num.is_integer_num D) || Num.le_num D num_0 then
    failwith "BLC_CERT: invalid cleared denominator";
  let int_w q =
    let w = Num.mult_num q D in
    if not (Num.is_integer_num w) then
      failwith "BLC_CERT: non-integral cleared weight";
    w in
  (* Equality combination `EL = ER'. *)
  let eq_pieces = List.filter_map (fun i ->
      let (_,_,_,mk) = eq_arr.(i) in
      let w = int_w (lam i) in
      if Num.eq_num w num_0 then None
      else Some(blc_eq_scale (mk ()) w)) (List.init n_eq (fun i -> i)) in
  let eq_combo_opt =
    match eq_pieces with
    | [] -> None
    | p0 :: ps -> Some(List.fold_left blc_eq_add p0 ps) in
  (* Inequality combination `0 <= I_sum'. *)
  let le_pieces = ref [] in
  for j = 0 to n_ineq - 1 do
    let (kind,a,b,_,mk) = ineq_arr.(j) in
    let m = int_w (mu j) in
    if Num.lt_num m num_0 then
      failwith "BLC_CERT: negative inequality multiplier";
    if not (Num.eq_num m num_0) then begin
      let h0 = nonneg_ineq_th kind a b (mk ()) in
      let p = rand (concl h0) in
      if Num.eq_num m num_1 then le_pieces := (h0, p) :: !le_pieces
      else begin
        let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                   (CONJ (blc_pos_le m) h0) in
        le_pieces := (hs, rand (concl hs)) :: !le_pieces
      end
    end
  done;
  (match !proof_of_node_opt with
   | None -> ()
   | Some proof_of_node ->
       for k = 0 to n_cut - 1 do
         let m = int_w (mu_cut k) in
         if Num.lt_num m num_0 then
           failwith "BLC_CERT: negative cut multiplier";
         if not (Num.eq_num m num_0) then begin
           let th_cut = proof_of_node (!base_count_ref + k) in
           let p = rand (concl th_cut) in
           if Num.eq_num m num_1 then
             le_pieces := (th_cut, p) :: !le_pieces
           else begin
             let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                        (CONJ (blc_pos_le m) th_cut) in
             le_pieces := (hs, rand (concl hs)) :: !le_pieces
           end
         end
       done);
  let nu_w = int_w nu in
  if Num.lt_num nu_w num_0 then
    failwith "BLC_CERT: negative goal-negation multiplier";
  if not (Num.eq_num nu_w num_0) then begin
    let ptm = BRIDGE_INT_LE zero_tm n_tm in
    let h0 = ASSUME ptm in
    if Num.eq_num nu_w num_1 then le_pieces := (h0, n_tm) :: !le_pieces
    else begin
      let hs = MP (ISPECL [bridge_int_lit nu_w; n_tm] INT_LE_MUL)
                 (CONJ (blc_pos_le nu_w) h0) in
      le_pieces := (hs, rand (concl hs)) :: !le_pieces
    end
  end;
  let le_pieces = List.rev !le_pieces in
  let (h_le_sum, i_sum_tm) =
    match le_pieces with
    | [] -> (ISPEC zero_tm INT_LE_REFL, zero_tm)
    | (h0, p0) :: rest ->
        List.fold_left (fun (h, p) (h2, p2) ->
            let h' = MP (ISPECL [p; p2] INT_LE_ADD) (CONJ h h2) in
            (h', rand (concl h'))) (h0, p0) rest in
  let minus_D_tm = bridge_int_lit (Num.minus_num D) in
  let h_isum_eq =
    match eq_combo_opt with
    | None ->
        blc_prove_int_ring (mk_eq(i_sum_tm, minus_D_tm))
    | Some eq_combo ->
        let el = lhand (concl eq_combo)
        and er = rand (concl eq_combo) in
        let eq_delta = mk_binop sub_tm el er in
        let h_eq0 = EQ_MP (SYM (ISPECL [el; er] INT_SUB_0)) eq_combo in
        let h_add_zero =
          TRANS (MK_COMB(AP_TERM bridge_int_add_tm h_eq0, REFL i_sum_tm))
                (ISPEC i_sum_tm INT_ADD_LID) in
        let h_id =
          blc_prove_int_ring (mk_eq(mk_binop bridge_int_add_tm eq_delta i_sum_tm,
                      minus_D_tm)) in
        TRANS (SYM h_add_zero) h_id in
  let h_le_false = EQ_MP (AP_TERM le_zero_tm h_isum_eq) h_le_sum in
  let p_ground = BRIDGE_INT_LE zero_tm minus_D_tm in
  let h_not_ground =
    let hP = ASSUME p_ground in
    NOT_INTRO (DISCH p_ground (EQ_MP (INT_LE_CONV p_ground) hP)) in
  let fth = MP (NOT_ELIM h_not_ground) h_le_false in
  let p_neg = BRIDGE_INT_LE zero_tm n_tm in
  let h_not_neg = NOT_INTRO (DISCH p_neg fth) in
  let h_goal = EQ_MP (SPEC g_tm BLC_NOT_NEG_GE) h_not_neg in
  h_goal;;

let blc_linear_cert_prove ths goal =
  let hyps_terms = List.map concl ths in
  let goff = `(-):int->int->int` in
  let finish h_goal =
    let th = itlist (fun tm t -> DISCH tm t) hyps_terms h_goal in
    let expected = bridge_mk_imps ths goal in
    if not (aconv (concl th) expected) then
      failwith "BLC_CERT: conclusion mismatch";
    if hyp th <> [] then
      failwith "BLC_CERT: certificate left hypotheses";
    th in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      let g_tm = mk_binop goff b a in
      let h_raw = blc_cert_nonneg hyps_terms g_tm in
      finish (EQ_MP (ISPECL [b; a] INT_SUB_LE) h_raw)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      let a1 = mk_binop bridge_int_add_tm a (bridge_int_lit num_1) in
      let g_tm = mk_binop goff b a1 in
      let h_raw = blc_cert_nonneg hyps_terms g_tm in
      let h_le = EQ_MP (ISPECL [b; a1] INT_SUB_LE) h_raw in
      finish (EQ_MP (SYM (ISPECL [a; b] INT_LT_DISCRETE)) h_le)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      let l = lhand goal and r = rand goal in
      let h_lr = EQ_MP (ISPECL [r; l] INT_SUB_LE)
                   (blc_cert_nonneg hyps_terms (mk_binop goff r l)) in
      let h_rl = EQ_MP (ISPECL [l; r] INT_SUB_LE)
                   (blc_cert_nonneg hyps_terms (mk_binop goff l r)) in
      let h_eq = EQ_MP (ISPECL [l; r] INT_LE_ANTISYM) (CONJ h_lr h_rl) in
      finish h_eq
  | _ when aconv goal `F` ->
      let h = blc_cert_nonneg hyps_terms
          (bridge_int_lit (Num.minus_num num_1)) in
      let p_ground = concl h in
      finish (EQ_MP (INT_LE_CONV p_ground) h)
  | _ -> failwith "BLC_CERT: unsupported goal shape";;

(* The guarded implication close used by the CMUL closure searches.  Above the
   threshold only the bounded explicit linear certificate is attempted; there
   is no fallback to general `INT_ARITH_TAC' over a large hypothesis bundle. *)
let blc_prove_imps label ths goal =
  let n = List.length ths in
  let before = (Gc.quick_stat ()).Gc.live_words in
  try blc_linear_cert_prove ths goal
  with Failure s ->
    blc_reclaim_after_failure before;
    if n <= blc_int_arith_guard_limit then begin
      try blc_guarded_int_arith label ths goal
      with Failure s2 ->
        blc_reclaim_after_failure before;
        failwith (blc_truncate_failure_message s2)
    end else
      let msg =
        if s = "BLC_CERT_NOMATCH" then
          Printf.sprintf
            "BLC_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
            label n
        else
          Printf.sprintf
            "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d): %s"
            label n blc_int_arith_guard_limit s in
      failwith (blc_truncate_failure_message msg);;

(* END BRIDGE_LC_STANDALONE *)

(* remove the `+ &0' and `-- &1 *' artefacts the normalisation leaves behind;
   they are semantically inert but multiply the linear forms the prover
   builds. *)
let bridge_int_clean_rules =
  [INT_ADD_LID; INT_ADD_RID; INT_MUL_LID; INT_MUL_RID;
   INT_MUL_LZERO; INT_MUL_RZERO; INT_NEG_LMUL; INT_MUL_LNEG; INT_NEG_NEG;
   INT_NEG_0];;

let bridge_clean_th th = REWRITE_RULE bridge_int_clean_rules th;;

(* A *deep* flattening conversion: every integer subterm is replaced by the
   canonical `sum k_i * atom_i + c' built from its linear form.  The IX.70
   residue is full of nested `B * (B * (B * a + b) + c) + d' coefficients, and
   the rational prover's monomial expansion of those is what exhausted the
   stack; the flat form `B^3 * a + B^2 * b + B * c + d' is decided in 0.2 s
   (probe `A_zero', `research/receipts/ix78-oracle-arithmetic-close.md').
   Each rewrite is proved by `INT_RING', so nothing is asserted. *)
let rec bridge_flat_conv tm =
  if type_of tm = `:int` then
    (match bridge_lf_of_term tm with
     | Some lf ->
         let flat = bridge_lf_term lf in
         if aconv flat tm then REFL tm
         else (try prove(mk_eq(tm, flat), CONV_TAC INT_RING)
               with _ -> REFL tm)
     | None -> REFL tm)
  else if is_comb tm then
    MK_COMB(bridge_flat_conv (rator tm), bridge_flat_conv (rand tm))
  else if is_abs tm then
    ABS (fst (dest_abs tm)) (bridge_flat_conv (snd (dest_abs tm)))
  else REFL tm;;

let bridge_flat_th th = CONV_RULE bridge_flat_conv th;;

let bridge_clean_tm tm =
  try snd (dest_eq (concl (REWRITE_CONV bridge_int_clean_rules tm)))
  with _ -> tm;;

let bridge_bitval_bool t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None;;

(* The fallback close: case-split every *still undetermined* carry (the oracle
   has already decided the pinned ones), reduce `&(bitval b)' with
   BITVAL_CLAUSES, and let linear arithmetic see only the val atoms.  This is
   the IX.70 route done on the *reduced* system -- the oracle has already
   removed the carry whose integrality is load-bearing, and the residual is
   flat -- so the split is small and each branch is a pure value equation. *)
let bridge_split_close ants goal =
  let n = List.length ants in
  if n > blc_int_arith_guard_limit then
    failwith (Printf.sprintf
      "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for bridge_split_close on %d assumptions (limit %d)"
      n blc_int_arith_guard_limit)
  else
    let bools = List.fold_left (fun acc th ->
        List.fold_left (fun acc t ->
            match bridge_bitval_bool t with
            | Some b when not (List.exists (aconv b) acc) -> b :: acc
            | _ -> acc)
          acc (find_terms (fun _ -> true) (concl th))) [] ants in
    let bools = List.rev bools in
    let tac =
      EVERY (List.map (fun b ->
          ASM_CASES_TAC b THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) bools)
      THEN INT_ARITH_TAC in
    prove(bridge_mk_imps ants goal, tac);;

let bridge_prove_from sups goal =
  let th = blc_prove_imps "bridge_prove_from" sups goal in
  List.fold_left (fun acc h -> MP acc h) th sups;;

(* try `v = k' from the definition and the cone; returns the proof or None *)
let bridge_try_value def_th cone v k =
  let ants = def_th :: List.map (fun (th,_,_) -> th) cone in
  try
    let goal = mk_eq(v, bridge_int_lit k) in
    let th = blc_prove_imps "bridge_try_value" ants goal in
    Some(List.fold_left (fun acc h -> MP acc h) th ants)
  with _ -> None;;

(* facts for every carry that is the pivot of a definition.  The *decision*
   comes from the exact interval relaxation above; the procedure is asked only
   to *prove* a value the relaxation already pinned. *)
let bridge_val_gt b thr =
  match b with
  | Some(v,s) -> Num.lt_num thr v || (Num.eq_num v thr && s)
  | None -> false;;

let bridge_val_lt b thr =
  match b with
  | Some(v,s) -> Num.lt_num v thr || (Num.eq_num v thr && s)
  | None -> false;;

let bridge_val_le b thr =
  match b with Some(v,_) -> Num.le_num v thr | None -> false;;

let bridge_val_ge b thr =
  match b with Some(v,_) -> Num.le_num thr v | None -> false;;

(* `0', `1' or `None', from `k * v + rest = 0' and the interval relaxation *)
let bridge_carry_value tbl ineqs v form =
  let k = bridge_lf_coeff_in v form in
  if Num.eq_num k num_0 then None else
  let rest = bridge_lf_add form
               (bridge_lf_neg (bridge_lf_scale k ([ (v, num_1) ], num_0))) in
  let (lo_v, hi_v) = bridge_lookup_bound tbl v in
  let rest_lo = bridge_lo_of_neg tbl ineqs rest
  and rest_hi = bridge_hi tbl ineqs rest in
  let one = num_1 in
  if Num.lt_num num_0 k then
    (* v = -rest/k : v < 1 <=> rest > -k ; v > 0 <=> rest < 0 *)
    (if bridge_val_gt rest_lo (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_lt rest_hi num_0 && bridge_val_le hi_v one
     then Some one else None)
  else
    (* v = rest/(-k) : v < 1 <=> rest < -k ; v > 0 <=> rest > 0 *)
    (if bridge_val_lt rest_hi (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_gt rest_lo num_0 && bridge_val_le hi_v one
     then Some one else None);;

let bridge_oracle_facts defs ineqs all_hyps =
  let tbl = bridge_direct_bounds ineqs in
  let out = ref [] in
  (* XXX.C: a fact the pre-split hoist already assumed (`aconv` on `v = &0' /
     `v = &1') is inherited by this branch; re-proving it by relaxation is pure
     repetition.  The match is only against a hypothesis already in scope, so no
     kernel step and no new assumption is introduced; no match is the old
     behaviour. *)
  let assumed v =
    List.find_opt (fun th ->
        match concl th with
        | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
            aconv a v &&
            (aconv b (bridge_int_lit num_0) ||
             aconv b (bridge_int_lit num_1))
        | _ -> false) all_hyps in
  List.iter (fun (v, sup, form) ->
      if bridge_is_bitval_atom v then begin
        let atoms = bridge_lf_atoms form in
        let cone = bridge_cone atoms ineqs in
        let decided = bridge_carry_value tbl ineqs v form in
        match decided with
        | None ->
            bridge_slice_note "ORACLE undetermined %s why=relaxation"
              (string_of_term v)
        | Some k ->
          (match assumed v with
           | Some th ->
               bridge_slice_note "ORACLE fact %s = %s reused why=antecedent-hoist"
                 (string_of_term v) (Num.string_of_num k);
               out := th :: !out
           | None ->
            let def_th = bridge_prove_from sup (bridge_lf_eq form) in
            (match bridge_try_value def_th cone v k with
             | Some th ->
                 bridge_slice_note "ORACLE fact %s = %s why=relaxation"
                   (string_of_term v) (Num.string_of_num k);
                 out := th :: !out
             | None ->
                 (* the relaxation's interval said so, but the procedure could
                    not prove it from the local cone; the *tactic* is the
                    arbiter, so the fact is not emitted. *)
                 bridge_slice_note
                   "ORACLE undetermined %s why=not-proved-from-cone"
                   (string_of_term v)))
      end) defs;
  List.rev !out;;

(* ========================================================================= *)
(* 6c.2c The zero test: `word_join' and `word_or' agree on being zero.        *)
(*                                                                           *)
(* A complement routine tests its input for zero with an OR of its limbs,    *)
(* while the reference function's guard is an equality on the whole word     *)
(* built by `word_join'.  BITBLAST does not connect those two encodings       *)
(* (measured: `word_join a b = word 0 ==> word_or a b = word 0' comes back    *)
(* SATISFIABLE), so the link is made here, as a word identity valid for every *)
(* width and every pair of limbs.  The algebraic close needs the same link:  *)
(* the chain equations say `sum + n = p`, and the reference's guard says      *)
(* `n = 0'; without the fold the machine's `val(or n) != 0' branch is not     *)
(* refutable.  No curve constant occurs below.                               *)
(* ========================================================================= *)

let WORD_JOIN_EQ_0 = prove
 (`!x:M word y:N word.
     dimindex(:M) + dimindex(:N) = dimindex(:P)
     ==> (((word_join:M word->N word->P word) x y = word 0) <=>
          (x = word 0 /\ y = word 0))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `val((word_join:M word->N word->P word) x y) =
    2 EXP dimindex(:N) * val(x:M word) + val(y:N word)`
  ASSUME_TAC THENL
   [MATCH_MP_TAC VAL_WORD_JOIN_SIMPLE THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[GSYM VAL_EQ_0] THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[ADD_EQ_0; MULT_EQ_0; EXP_EQ_0; ARITH_EQ] THEN
  SUBGOAL_THEN `~(2 EXP dimindex(:N) = 0)` (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[EXP_EQ_0; ARITH_EQ]; ALL_TAC] THEN
  CONV_TAC TAUT);;

(* the same statement instantiated at the actual limb/result widths, so the
   width side condition is discharged here and the rewrite needs no subgoal *)
let BRIDGE_JOIN_ZERO_CONV : conv =
  let conv tm =
    let (l,r) = dest_eq tm in
    let (j,args) = strip_comb l in
    if name_of j <> "word_join" || List.length args <> 2 then
      failwith "BRIDGE_JOIN_ZERO_CONV: not a join equation" else
    let x = List.nth args 0 and y = List.nth args 1 in
    (match r with
       Comb(Const("word",_),n) when n = `0` -> ()
     | _ -> failwith "BRIDGE_JOIN_ZERO_CONV: right side is not `word 0'");
    let mx = bridge_word_width (type_of x)
    and my = bridge_word_width (type_of y)
    and mp = bridge_word_width (type_of l) in
    let inst = INST_TYPE
      [bridge_finty mx, `:M`; bridge_finty my, `:N`; bridge_finty mp, `:P`]
      WORD_JOIN_EQ_0 in
    let th = SPECL [x;y] inst in
    let side = lhand(concl th) in
    let side_th = prove(side,
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
    MP th side_th in
  conv;;

(* fold both zero tests to a conjunction of limb-wise `= word 0', in the goal
   and in the hypotheses *)
let BRIDGE_ZERO_TEST_TAC : tactic = fun (asl,w) ->
  (RULE_ASSUM_TAC(REWRITE_RULE[WORD_OR_EQ_0]) THEN
   REWRITE_TAC[WORD_OR_EQ_0] THEN
   RULE_ASSUM_TAC(CONV_RULE (TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV)) THEN
   CONV_TAC(TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV) THEN
   RULE_ASSUM_TAC(REWRITE_RULE[CONJ_ACI]) THEN
   REWRITE_TAC[CONJ_ACI]) (asl,w);;

(* The algebraic close needs the same fold *plus* the val-level OR form (the
   accumulator hands the select condition as `val(or ...) <> 0') and the
   reduction of zero tests over already-substituted `word 0' limbs, so the
   impossible select branch becomes `F'.  Separate from the SAT fold above so
   the shipped x86 neg route is byte-for-byte the tactic it had. *)
(* The algebraic close meets the machine's zero test in *integer* form
   (`&(val(word_or ...)) = &0') only after the normalisation, so the OR fold is
   done there, by a rewrite that is exact on the actual type.  Applied to the
   goal and every hypothesis; a term with no OR is untouched. *)
let INT_VAL_WORD_OR_EQ_0 = prove
 (`!x:N word y:N word.
     (int_of_num(val(word_or x y)) = &0) <=>
     (int_of_num(val x) = &0 /\ int_of_num(val y) = &0)`,
  REWRITE_TAC[INT_OF_NUM_EQ; VAL_WORD_OR_EQ_0]);;

let BRIDGE_INT_OR_ZERO_CONV : conv =
  GEN_REWRITE_CONV TOP_DEPTH_CONV [INT_VAL_WORD_OR_EQ_0];;

let BRIDGE_ZERO_FOLD_TAC : tactic = fun (asl,w) ->
  (RULE_ASSUM_TAC(REWRITE_RULE[INT_SUB_RZERO]) THEN
   REWRITE_TAC[INT_SUB_RZERO] THEN
   RULE_ASSUM_TAC(CONV_RULE BRIDGE_INT_OR_ZERO_CONV) THEN
   CONV_TAC BRIDGE_INT_OR_ZERO_CONV) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 6c.2c2 Canonicalise the machine's zero selector before the first split.     *)
(*                                                                           *)
(* XXVIII.D / XXIX.D.  The ARM `CMP X6, XZR' zero flag reaches the bridge as   *)
(*                                                                           *)
(*   val (word_sub V (word 0)) = 0                                           *)
(*                                                                           *)
(* (`arm_SUBS' on a zero subtrahend, `arm_CSEL ... Condition_NE'), and nothing *)
(* eliminates the subtraction before `BRIDGE_ALG_NORM_ASSUM' expands it with   *)
(* `INT_VAL_WORD_SUB_CASES'.  The splitter then keeps the impossible wrap      *)
(* branch `&(val V) + &2^64 = &0' (neg branches 8/10; receipt XXVII §4).  The  *)
(* human proof eliminates the subtraction first                               *)
(* (`REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0]',                    *)
(* bignum_neg_p25519.ml:82) and never sees the wrap.                          *)
(*                                                                           *)
(* This is the same reduction, applied to the goal and every hypothesis       *)
(* *before* the first conditional split and before arithmetic normalisation:   *)
(*                                                                           *)
(*   val (word_sub x (word 0)) = 0  <=>  x = word 0   (VAL_EQ_0, WORD_SUB_EQ_0) *)
(*   word_or a b = word 0        <=>  a = word 0 /\ b = word 0  (WORD_OR_EQ_0) *)
(*   word_join a b = word 0      <=>  a = word 0 /\ b = word 0  (WORD_JOIN_EQ_0,*)
(*                                                   BRIDGE_JOIN_ZERO_CONV)   *)
(*   bignum_of_wordlist l = 0    <=>  ALL (\x. x = word 0) l                  *)
(*                                            (BIGNUM_OF_WORDLIST_EQ_0, ALL)  *)
(*                                                                           *)
(* and the resulting conjunction is put in `CONJ_ACI' normal form, so the      *)
(* machine's OR zero test and the reference's own `if x = word 0' are the      *)
(* *same* term and the splitter makes one case split, not two (the human's two *)
(* branches), with no `word_sub' inside a zero test left for the normaliser    *)
(* to expand.  Both int shapes (`&(val (word_sub x (word 0))) = &0', the      *)
(* normalised form a hypothesis has by then) and num shapes are handled.       *)
(*                                                                           *)
(* Every step is an equation of the term, produced by the kernel's rewrite     *)
(* engine from library theorems: nothing is nominated in OCaml and then        *)
(* dropped, and `CONV_TAC' keeps the original goal as the proved statement.    *)
(* A term without one of these shapes is returned unchanged (REFL), so the     *)
(* old route is the fallback and no other task sees a different goal.          *)
(* ------------------------------------------------------------------------- *)

let bridge_is_word_zero tm =
  try match tm with
    | Comb(Const("word",_),n) -> dest_numeral n = num_0
    | _ -> false
  with _ -> false;;

(* `BRIDGE_JOIN_ZERO_CONV' closes one join; a 256-bit value is a nest of      *)
(* joins, so the fold has to be iterated over the terms it produces.  The      *)
(* explicit recursion is used because `TOP_DEPTH_CONV' here rewrote only the   *)
(* outermost equation (measured: the two-limb fact was left in the split      *)
(* condition).                                                                *)
let rec BRIDGE_JOIN_ZERO_DEEP_CONV tm =
  let th =
    try BRIDGE_JOIN_ZERO_CONV tm
    with Failure _ ->
      if is_comb tm then
        MK_COMB (BRIDGE_JOIN_ZERO_DEEP_CONV (rator tm),
                 BRIDGE_JOIN_ZERO_DEEP_CONV (rand tm))
      else if is_abs tm then
        let (v,b) = dest_abs tm in
        ABS v (BRIDGE_JOIN_ZERO_DEEP_CONV b)
      else REFL tm in
  if aconv (rand (concl th)) tm then th
  else TRANS th (BRIDGE_JOIN_ZERO_DEEP_CONV (rand (concl th)));;

(* `val (word_sub x (word 0))' -- the CMP/CSEL zero test *)
let bridge_is_zero_sub_selector tm =
  try
    let (f,arg) = dest_comb tm in
    if name_of f <> "val" then false else
    let (op,args) = strip_comb arg in
    name_of op = "word_sub" && List.length args = 2 &&
    bridge_is_word_zero (List.nth args 1)
  with _ -> false;;

let bridge_is_num_zero r =
  try is_numeral r && dest_numeral r = num_0 with _ -> false;;

(* Which zero-test shape is this equation?  Pure, so it only nominates; the     *)
(* rewrite below is the kernel check.  A string tag: the answer is one `let'.   *)
let BRIDGE_ZERO_SELECT_TEST tm =
  try
    let (l,r) = dest_eq tm in
    let head t = name_of (fst (strip_comb t)) in
    if bridge_is_word_zero r && head l = "word_join" then "join"
    else if bridge_is_num_zero r && head l = "bignum_of_wordlist" then "bignum"
    else if bridge_is_num_zero r && bridge_is_zero_sub_selector l then "num"
    else if (match r with
             | Comb(Const("int_of_num",_),n) -> dest_numeral n = num_0
             | _ -> false) &&
            (let (f,a) = dest_comb l in
             name_of f = "int_of_num" && bridge_is_zero_sub_selector a)
    then "int"
    else "none"
  with _ -> "none";;

let bridge_nominates_zero_selector tm =
  List.exists (fun t -> BRIDGE_ZERO_SELECT_TEST t <> "none")
    (find_terms (fun t -> is_comb t && can dest_eq t) tm);;

let BRIDGE_ZERO_SELECT_CONV : conv = fun tm ->
  match BRIDGE_ZERO_SELECT_TEST tm with
  | "bignum" -> REWRITE_CONV[BIGNUM_OF_WORDLIST_EQ_0; ALL; CONJ_ACI] tm
  | "join" -> (BRIDGE_JOIN_ZERO_DEEP_CONV THENC REWRITE_CONV[CONJ_ACI]) tm
  | "num" ->
      REWRITE_CONV[VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0; CONJ_ACI] tm
  | "int" ->
      REWRITE_CONV[INT_OF_NUM_EQ; VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0;
                  CONJ_ACI] tm
  | _ -> failwith "BRIDGE_ZERO_SELECT_CONV: no zero-selector shape";;

(* The conversion is run only where the pure test nominates a shape: traversing  *)
(* a large term with `DEPTH_CONV' rebuilds it with `MK_COMB'/`ABS' even when     *)
(* nothing matches, which costs inferences (measured: add +221) without touching *)
(* the goal.  So a term with no zero selector is left exactly as it was.        *)
let bridge_canon_zero_rule th =
  if bridge_nominates_zero_selector (concl th) then
    CONV_RULE (DEPTH_CONV BRIDGE_ZERO_SELECT_CONV) th
  else th;;

(* `RULE_ASSUM_TAC' is not free: this HOL Light rebuilds the assumption list     *)
(* with `LABEL_TAC' (kernel steps per hypothesis), so it is only run when an     *)
(* assumption actually nominates a shape (measured: an unconditional call cost  *)
(* add +24 inferences for no change).                                          *)
let BRIDGE_CANON_ZERO_SELECT_TAC : tactic = fun (asl,w) ->
  let in_asl = List.exists (fun (_,th) -> bridge_nominates_zero_selector (concl th)) asl
  and in_goal = bridge_nominates_zero_selector w in
  (if in_asl || in_goal then
     bridge_slice_note "LEVER selector-fold result=checked"
   else
     bridge_slice_note "LEVER selector-fold result=not-used reason=no-zero-selector");
  ((if in_asl then RULE_ASSUM_TAC bridge_canon_zero_rule
    else ALL_TAC) THEN
   (if in_goal then
      CONV_TAC (DEPTH_CONV BRIDGE_ZERO_SELECT_CONV)
    else ALL_TAC)) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* 6c.3c Aggregate, don't eliminate (XIX.C1).                                 *)
(*                                                                           *)
(* IX.78 measured the exact defect: eliminating every internal carry by      *)
(* Gauss-Jordan destroys the chain aggregate because the top carry becomes a *)
(* pivot with a `B^n' coefficient (`c8'-type definitions carrying            *)
(* `2^256 * &(bitval carry_s8)'), and `INT_ARITH' then either omits the raw  *)
(* relation `M + N = W + B^n * c_n' or blows up.  The human proof never       *)
(* eliminates: `GEN_DECARRY_RULE'/`DECARRY_RULE' sum the per-limb equations  *)
(* with the digit weights, and the internal carries cancel by construction.   *)
(*                                                                           *)
(* That is done here, exactly, with integer weights.  Nothing is solved for:  *)
(* the weights ARE the digit positions, and they are recovered from the       *)
(* theorem's own equations, not from a per-curve template:                    *)
(*                                                                           *)
(*   - a *limb equation* is an integer equation carrying at least one         *)
(*     `&(bitval c)' atom and at least one atom that is not a carry;          *)
(*   - two limb equations are *linked* when they share a carry atom; the link  *)
(*     points from the equation where that atom has coefficient magnitude     *)
(*     `B > 1' (the outgoing carry of a limb) to the equation where it has    *)
(*     magnitude `1' (the incoming carry of the next limb);                   *)
(*   - a chain is a connected component that is a directed path, rooted at    *)
(*     its in-degree-zero equation; its weight list is `1, B, B^2, ...';      *)
(*   - the aggregate is the weighted sum of the equations, so the internal     *)
(*     carries cancel and only the raw sum, the written sum and the top carry *)
(*     survive.                                                               *)
(*                                                                           *)
(* `B', the number of limbs and the weights therefore come from the term      *)
(* structure of this theorem's hypotheses.  If the structure is not a set of  *)
(* disjoint `(outgoing B, incoming 1)' paths, no aggregate is emitted and the *)
(* close behaves exactly as it did in IX.78 -- no regression.                 *)
(*                                                                           *)
(* The combination is built as a *proof*: each premise is flattened, scaled    *)
(* by `AP_TERM (( * ) w)', and the equations are added by `MK_COMB'.  The sum  *)
(* is then normalised to the canonical flat form by `INT_RING', which is a    *)
(* ring identity, not a search.  The integer weights are the certificate      *)
(* XIX.D1 asks for, and are printed in phase mode.                            *)
(* ------------------------------------------------------------------------- *)

let bridge_eq_scale th k =
  if Num.eq_num k num_1 then th
  else AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th;;

let bridge_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2);;

(* carry atoms with a non-zero coefficient *)
let bridge_carry_coeffs form =
  List.filter (fun (t,k) -> bridge_is_bitval_atom t && not (Num.eq_num k num_0))
    (fst form);;

let bridge_limb_equation form =
  let (xs,_) = form in
  bridge_carry_coeffs form <> [] &&
  List.exists (fun (t,_) -> not (bridge_is_bitval_atom t)) xs;;

(* one edge per carry atom shared by exactly two limb equations, from the
   larger coefficient magnitude to the smaller; any ambiguous sharing makes
   the whole structure unusable (`false') rather than guessed at. *)
let bridge_chain_edges forms =
  let n = Array.length forms in
  let occs = ref [] in
  for i = 0 to n - 1 do
    List.iter (fun (t,_) -> occs := (t,i) :: !occs) (bridge_carry_coeffs forms.(i))
  done;
  let edges = ref [] and clean = ref true in
  List.iter (fun (t,_) ->
      let occ = List.filter (fun (u,_) -> aconv u t) !occs in
      match occ with
      | [_] -> ()   (* an end-of-chain carry (top outgoing, or carry-in): no link *)
      | [(_,i); (_,j)] when i <> j ->
          (let ki = bridge_lf_coeff_in t forms.(i)
           and kj = bridge_lf_coeff_in t forms.(j) in
           let ai = Num.abs_num ki and aj = Num.abs_num kj in
           (* the signs must be opposite: that is what cancels *)
           if Num.lt_num num_0 (Num.mult_num ki kj) then clean := false
           else if Num.eq_num ai aj then clean := false
           else if Num.lt_num ai aj then
             edges := (j,i) :: !edges
           else edges := (i,j) :: !edges)
      | _ ->
          bridge_slice_note "AGGREGATE link %s occ=%d"
            (string_of_term t) (List.length occ);
          clean := false) !occs;
  let uniq = List.fold_left (fun a e -> if List.mem e a then a else e :: a) [] !edges in
  (List.rev uniq, !clean);;

(* the ordered path through one component, or `None' *)
let bridge_chain_path comp edges =
  let out_deg i = List.length (List.filter (fun (a,_) -> a = i) edges)
  and in_deg i = List.length (List.filter (fun (_,b) -> b = i) edges) in
  let roots = List.filter (fun i -> in_deg i = 0) comp in
  match roots with
  | [r] ->
      if List.exists (fun i -> out_deg i > 1 || in_deg i > 1) comp then None
      else if List.length edges <> List.length comp - 1 then None
      else
        (let rec go acc i =
           if out_deg i = 0 then List.rev (i :: acc)
           else
             (match List.find_opt (fun (a,_) -> a = i) edges with
              | Some (_,j) -> go (i :: acc) j
              | None -> List.rev (i :: acc)) in
         Some (go [] r))
  | _ -> None;;

(* the shared carry atom of two linked equations and the limb base, or None *)
let bridge_chain_link form1 form2 =
  let shared = List.find_opt (fun (t,_) ->
      bridge_is_bitval_atom t &&
      not (Num.eq_num (bridge_lf_coeff_in t form2) num_0))
    (bridge_carry_coeffs form1) in
  match shared with
  | None -> None
  | Some (t,_) ->
      let k1 = bridge_lf_coeff_in t form1 and k2 = bridge_lf_coeff_in t form2 in
      let a1 = Num.abs_num k1 and a2 = Num.abs_num k2 in
      if Num.le_num a1 num_1 || not (Num.eq_num a2 num_1) then None
      else Some (a1);;

(* weights `1, B, B^2, ...' for a path, or `None' if the base is not a single
   value shared by every link *)
let bridge_chain_weights forms path =
  let rec go acc prev = function
    | [] -> Some (List.rev acc)
    | i::rest ->
        (match prev with
         | None -> go ((i, num_1) :: acc) (Some i) rest
         | Some p ->
             (match bridge_chain_link forms.(p) forms.(i) with
              | None -> None
              | Some b ->
                  let w = Num.mult_num b (List.assoc p acc) in
                  go ((i, w) :: acc) (Some i) rest)) in
  go [] None path;;

(* proof of the weighted sum, normalised to the flat canonical form *)
let bridge_chain_aggregate chain =
  let scaled = List.map (fun (n,w) -> (w, bridge_flat_th n)) chain in
  match scaled with
  | [] -> None
  | (w0,th0)::rest ->
      (try
         let folded =
           List.fold_left (fun acc (w,th) ->
               bridge_eq_add acc (bridge_eq_scale th w))
             (bridge_eq_scale th0 w0) rest in
         let comb = List.fold_left (fun acc (w,th) ->
             match bridge_lf_row_of_thm th with
             | Some f -> bridge_lf_add acc (bridge_lf_scale w f)
             | None -> failwith "premise is not linear") ([], num_0) scaled in
         let target = bridge_lf_eq comb in
         let l' = lhand target and r' = rand target in
         let l = lhand (concl folded) and r = rand (concl folded) in
         (* folded is `l = r'.  The canonical form is obtained by *difference*:
            `INT_RING' proves `l - r = l' - r'' (a polynomial identity), and
            `l - r = 0', `l' - r' = 0' is the same equation.  No search. *)
         let sub = `(-):int->int->int` in
         let th_ring =
           prove(mk_eq(mk_binop sub l r, mk_binop sub l' r'),
                 CONV_TAC INT_RING) in
         let sub_refl =
           prove(mk_eq(mk_binop sub r r, bridge_int_lit num_0),
                 REWRITE_TAC[INT_SUB_REFL]) in
         let th_lr =
           TRANS (AP_THM (AP_TERM sub folded) r) sub_refl in
         let th_ld = TRANS (SYM th_ring) th_lr in
         let th_res =
           EQ_MP (ISPECL [l'; r'; bridge_int_lit num_0] INT_EQ_SUB_RADD) th_ld in
         Some (REWRITE_RULE[INT_ADD_LID] th_res)
       with e ->
         bridge_slice_note "AGGREGATE dropped: %s" (Printexc.to_string e);
         None);;

(* every aggregate this theorem's equations support.  Each result is the
   proved equation; the weights and premise count are printed with it. *)

(* XXXII.2: the chain aggregate is a theorem about the *selected chain alone*,
   so every branch that inherits those limb equations rebuilds an identical
   theorem.  Measured on `neg` (XXX.F 5.3): five constructions of the same term,
   59,190 inferences, design ceiling 46,977.  The cache is keyed on the chain's
   own limb theorems -- not on every limb in scope, because a branch adds
   conditions and those must not defeat a legitimate reuse -- and it reuses a
   theorem only when *every hypothesis it carries is present in the current proof
   context* (the branch's assumptions and the limb equations).  A cached theorem
   is an ordinary kernel theorem and the kernel re-checks every use.  A miss
   rebuilds exactly as before, so a context whose equations differ loses nothing
   but the reuse. *)
(* T11.126.14: the memo tables below are attempt-scoped and bounded.  A
   proof's close may reuse a constructed aggregate or carrier kit across its
   branches, but no entry may survive the attempt.  The public algebraic
   entry points (and the shared close) wrap their tactic in
   `bridge_attempt_tac', which clears every cache on entry and on every exit
   path (return or exception).  The cap bounds growth even inside one attempt
   with many branches.  Clearing is explicit source-level lifetime management,
   not a forced GC. *)
let bridge_cache_limit = 64;;

let bridge_cache_bounded_cons entry entries =
  let rec keep n = function
    | [] -> []
    | _ when n <= 0 -> []
    | x :: xs -> x :: keep (n - 1) xs in
  entry :: keep (bridge_cache_limit - 1) entries;;

let bridge_aggregate_cache : (string * thm) list ref = ref [];;
let bridge_aggregate_context : term list ref = ref [];;

let bridge_aggregates eqs =
  let context = !bridge_aggregate_context in
  bridge_aggregate_context := [];
  let limbs = List.filter (fun (_,f) -> bridge_limb_equation f) eqs in
  let arr = Array.of_list limbs in
  let forms = Array.map snd arr in
  let n = Array.length arr in
  if n < 2 then begin
    bridge_slice_note "LEVER aggregate-cache result=none reason=fewer-than-two-limbs";
    []
  end else
  let in_context t = List.exists (aconv t) context in
  let reusable th =
    List.for_all in_context (hyp th) &&
    List.for_all (fun (limb,_) -> List.for_all in_context (hyp limb)) limbs in
  (* the selected chain's own premises, in path order, as the cache key *)
  let chain_key wpath =
    String.concat "\n"
      (List.map (fun (i,w) ->
           Num.string_of_num w ^ ":" ^
           string_of_term (concl (fst arr.(i)))) wpath) in
  let (edges, clean) = bridge_chain_edges forms in
  if not clean then begin
    bridge_slice_note "AGGREGATE none: carry links are not disjoint paths";
    bridge_slice_note "LEVER aggregate-cache result=none reason=not-disjoint-paths";
    []
  end else
  let parent = Array.init n (fun i -> i) in
  let rec root i =
    if parent.(i) = i then i
    else (let r = root parent.(i) in parent.(i) <- r; r) in
  List.iter (fun (i,j) ->
      let ri = root i and rj = root j in
      if ri <> rj then parent.(ri) <- rj) edges;
  let nodes = List.init n (fun i -> i) in
  let rec group acc = function
    | [] -> List.rev acc
    | x::xs ->
        let r = root x in
        let same, rest = List.partition (fun y -> root y = r) xs in
        group ((x :: same) :: acc) rest in
  let comps = group [] nodes in
  List.filter_map (fun comp ->
      let cedges = List.filter (fun (i,j) -> List.mem i comp && List.mem j comp) edges in
      match bridge_chain_path comp cedges with
      | None ->
          bridge_slice_note
            "LEVER aggregate-cache result=none reason=no-chain-path";
          None
      | Some path ->
          (match bridge_chain_weights forms path with
           | None ->
               bridge_slice_note
                 "LEVER aggregate-cache result=none reason=no-chain-weights";
               None
           | Some wpath ->
               let key = chain_key wpath in
               let build () =
                 match bridge_chain_aggregate
                         (List.map (fun (i,w) -> (fst arr.(i), w)) wpath) with
                 | None -> None
                 | Some th ->
                     let b = if List.length wpath > 1
                             then List.assoc (List.nth path 1) wpath else num_0 in
                     bridge_slice_note
                       "AGGREGATE limbs=%d base=%s weights=[%s] premises=%d conclusion=%s"
                       (List.length path) (Num.string_of_num b)
                       (String.concat ","
                          (List.map (fun (_,w) -> Num.string_of_num w) wpath))
                       (List.length wpath) (string_of_term (concl th));
                     bridge_aggregate_cache :=
                       bridge_cache_bounded_cons (key,th)
                         !bridge_aggregate_cache;
                     Some th in
               (match List.assoc_opt key !bridge_aggregate_cache with
                | Some th when reusable th ->
                    bridge_slice_note "AGGREGATE cache-hit limbs=%d"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=hit limbs=%d"
                      (List.length wpath);
                    Some th
                | Some _ ->
                    bridge_slice_note
                      "AGGREGATE cache-stale limbs=%d (rebuilding)"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=stale limbs=%d"
                      (List.length wpath);
                    build ()
                | None ->
                    bridge_slice_note "AGGREGATE cache-miss limbs=%d"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=miss limbs=%d"
                      (List.length wpath);
                    build ()))) comps;;

(* An integer equation that carries no `&(bitval c)' atom is not a limb of a
   carry chain: it is a *branch fact* such as a folded zero test
   (`val(join n) = 0') or the top-bit mask relation.  Such facts are not
   premises of any aggregate, so the aggregate sum does not state them and the
   close must keep them.  The chain rows themselves stay out (that is what the
   aggregate replaces; keeping both multiplies the prover's elimination). *)
let bridge_int_eq_has_carry th =
  match concl th with
  | Comb(Comb(Const("=",_),a),_) when type_of a = `:int` ->
      (match bridge_lf_row_of_thm th with
       | Some f -> List.exists bridge_is_bitval_atom (bridge_lf_vars f)
       | None -> true)
  | _ -> false;;

(* the top carry of a chain is decided by its aggregate, not by eliminating   *)
(* the chain: the aggregate is `M + N = W + B^n * c', `INT_ARITH' encodes     *)
(* integer discreteness through `INT_NOT_EQ', so `c = 0' follows from         *)
(* `M + N < B^n', `W >= 0' and `0 <= c <= 1'.  The fact is *proved*, and the  *)
(* premises are the aggregate and the same integer hypotheses as before.     *)
(* The carriers are the `&(bitval c)' atoms the aggregates mention; when an   *)
(* aggregate mentions more than one, only some of them are decided by the    *)
(* global context (the rest are branch facts).                               *)
let bridge_aggregate_carriers aggregates =
  List.fold_left (fun acc th ->
      match bridge_lf_row_of_thm th with
      | Some f ->
          List.fold_left (fun a t ->
              if bridge_is_bitval_atom t &&
                 not (List.exists (fun (u,_) -> aconv u t) a)
              then a @ [(t, th)] else a) acc (bridge_lf_vars f)
      | None -> acc) [] aggregates;;

(* ------------------------------------------------------------------------- *)
(* 6c.3b The carry-bound certificate (XXIX.B).                                *)
(*                                                                            *)
(* The aggregate is `A + K*c = 0' with `c' the top carry and `K' its          *)
(* coefficient.  The fact the close needs is `c = 0', and it follows from the *)
(* *bounds already in scope*, not from another arithmetic search:             *)
(*                                                                            *)
(*   K*c = -A.  Every atom of `A' is bounded (`&(val w) < 2^dimindex',        *)
(*   `&0 <= &(val w)', `&0 <= &(bitval b) <= &1'), and a weighted modulus     *)
(*   bound `N <= p' bounds one whole group.  If the interval bound on `K*c'   *)
(*   lies strictly on the side that rules out `c >= 1', then `c = 0':         *)
(*                                                                            *)
(*       c >= 1 ==> (K < 0  =>  K*c <= K)  and  (K > 0  =>  K*c >= K),        *)
(*                                                                            *)
(*   so an upper bound `K*c < K' (K > 0) or a lower bound `K*c > K' (K < 0)  *)
(*   closes it.  The bound is computed with exact `Num' arithmetic, so a      *)
(*   shape or value mismatch costs no inference.                              *)
(*                                                                            *)
(* Nothing here is width- or limb-specific: `B' and `n' are derived from the  *)
(* coefficient multiset of the aggregate itself (the smallest magnitude > 1   *)
(* is the limb base `B', every magnitude is a power of it, and `|K| = B^n').  *)
(* A second aggregate that shares atoms with the carrier row is used when the *)
(* bound needs it (`add'/`sub' carry a raw and a corrected aggregate); the    *)
(* elimination is an exact integer combination, so the certificate remains a  *)
(* certificate and not a solver trace.  The final proof is a kernel-checked   *)
(* `INT_ARITH' over only the equations that combination used, the bound       *)
(* hypotheses it read, and `&0 <= c'; the caller keeps the band/fact fallback *)
(* unchanged when the shape does not match or the certificate fails.          *)
(* ------------------------------------------------------------------------- *)

(* a one-atom integer hypothesis, as `k*x + c REL 0' with `REL' `>=' or `>' *)
let bridge_cert_atom_ineq th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y ->
           let f = bridge_lf_add y (bridge_lf_neg x) in
           (match fst f with
            | [(u,k)] when not (Num.eq_num k num_0) -> Some (u,k,snd f,false)
            | _ -> None)
       | _ -> None)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y ->
           let f = bridge_lf_add y (bridge_lf_neg x) in
           (match fst f with
            | [(u,k)] when not (Num.eq_num k num_0) -> Some (u,k,snd f,true)
            | _ -> None)
       | _ -> None)
  | _ -> None;;

(* `(atom, lower bound, upper bound)' where each bound is `(value, strict, thm)'
   and means `x > value' / `x >= value' (lower) or `x < value' / `x <= value'
   (upper).  The numeric core emits integer endpoints only (XXX.A2): a rational
   candidate `q' is rounded with the exact rules `x<q ==> x<=ceil(q)-1',
   `x<=q ==> x<=floor(q)', `x>q ==> x>=floor(q)+1', `x>=q ==> x>=ceil(q)'.
   Every emitted bound is non-strict because its value is an integer endpoint. *)
(* BEGIN BRIDGE_CERT_STANDALONE *)
let bridge_cert_bound_core k c strict =
  if Num.eq_num k num_0 then (None, None)
  else if Num.lt_num num_0 k then
    let q = Num.div_num (Num.minus_num c) k in
    let v = if strict then Num.add_num (Num.floor_num q) num_1
            else Num.ceiling_num q in
    (Some (v, false), None)
  else
    let ak = Num.abs_num k in
    let q = Num.div_num c ak in
    let v = if strict then Num.sub_num (Num.ceiling_num q) num_1
            else Num.floor_num q in
    (None, Some (v, false));;

(* join of two constraints on one atom: the tighter lower bound is the larger
   value (max); on a tie the strict `>' is the tighter. *)
let bridge_cert_join_lo a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,s1,_),Some(v2,s2,_) ->
      if Num.lt_num v1 v2 then b
      else if Num.lt_num v2 v1 then a
      else if s1 then a else if s2 then b else a;;

let bridge_cert_join_hi a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,s1,_),Some(v2,s2,_) ->
      if Num.lt_num v1 v2 then a
      else if Num.lt_num v2 v1 then b
      else if s1 then a else b;;

let bridge_cert_add tbl u lo hi =
  let (lo0,hi0) = try List.assoc u tbl with Not_found -> (None,None) in
  (u, (bridge_cert_join_lo lo0 lo, bridge_cert_join_hi hi0 hi))
  :: List.remove_assoc u tbl;;

(* the contribution of `k*x' to (lo,hi): increasing for k>0, decreasing for
   k<0, so the two endpoint bounds swap. *)
let bridge_cert_scaled k (l,h) =
  let scale bnd = match bnd with
    | None -> None
    | Some(v,s,th) -> Some(Num.mult_num k v, s, th) in
  if Num.lt_num num_0 k then (scale l, scale h) else (scale h, scale l);;

(* bounds of `sum k_i*x_i + c', with the hypotheses that establish each
   endpoint kept apart so only the queried direction travels to the proof. *)
let bridge_cert_form_bounds tbl form =
  let (xs,c) = form in
  let (lo,lps,hi,hps) =
    List.fold_left (fun (lo,lps,hi,hps) (t,k) ->
        let (l,h) = try List.assoc t tbl with Not_found -> (None,None) in
        let (cl,ch) = bridge_cert_scaled k (l,h) in
        let addl acc bnd = match acc,bnd with
          | None,_ | _,None -> None
          | Some(v0,s0),Some(v,s,_) -> Some(Num.add_num v0 v, s0 || s) in
        let plo = match cl with Some(_,_,th) -> [th] | None -> [] in
        let phi = match ch with Some(_,_,th) -> [th] | None -> [] in
        (addl lo cl, plo @ lps, addl hi ch, phi @ hps))
      (Some(c,false), [], Some(c,false), []) xs in
  (lo,lps,hi,hps);;

(* whether every coefficient and the constant of a form is an integer, i.e.
   whether the form takes integer values.  Only such a form may be rounded to
   the adjacent integer endpoint. *)
let bridge_cert_form_is_integer (xs,c) =
  Num.is_integer_num c &&
  List.for_all (fun (_,k) -> Num.is_integer_num k) xs;;

(* tighten a bound `v' on a form to an exact integer endpoint (XXX.A3).  For an
   integer-valued form, `x < q' gives `x <= ceil(q)-1' and `x <= q' gives
   `x <= floor(q)'.  A rational-valued form (a `rest' after a fractional
   multiplier) is not rounded: `v' is already a sound non-strict bound. *)
let bridge_cert_tighten_hi intform strict v =
  if not intform then v
  else if strict then Num.sub_num (Num.ceiling_num v) num_1
  else Num.floor_num v;;

(* one relational hypothesis, rewritten as an upper bound of a *rest* form:
   `target = alpha*f + rest' with `alpha < 0' and `f >= 0' (or `> 0'), so
   `target <= rest'.  Mirrors `bridge_rel_hi'. *)
let bridge_cert_rel_hi tbl target (th,f,strict) =
  ignore th; ignore strict;
  let (txs,_) = target and (fxs,_) = f in
  let shared = List.filter (fun (x,_) ->
      List.exists (fun (y,_) -> aconv x y) txs) fxs in
  match shared with
  | [] -> None
  | (x0,_)::_ ->
      let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
      if Num.eq_num kf num_0 then None else
      let alpha = Num.div_num k0 kf in
      let prop = List.for_all (fun (x,_) ->
          Num.eq_num (bridge_lf_coeff x txs)
                     (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
      if not prop || not (Num.lt_num alpha num_0) then None else
      Some (bridge_lf_add target (bridge_lf_neg (bridge_lf_scale alpha f)));;

(* the tightest upper bound over the per-atom table and every *combination*
   of relational hypotheses: each application bounds one weighted group
   (`N < p' then `M < p'), and the recursion is what lets `add' retire the
   top carry before the split, where the two modulus bounds are separate
   hypotheses and no single one suffices.  `(value, premises)'. *)
(* `rels' is `(key, label, form, strict)'; `eq' compares keys so the relation
   just used (and every relation with the same key) is not reused, and
   `label' is the opaque payload a caller collects as a premise.  Keeping key
   and label separate lets this numeric core run outside HOL Light. *)
let rec bridge_cert_hi eq depth tbl rels target =
  let intform = bridge_cert_form_is_integer target in
  let (_,_,hi0,pr0) = bridge_cert_form_bounds tbl target in
  let best0 = match hi0 with
    | Some(v,_) -> Some(bridge_cert_tighten_hi intform false v, pr0)
    | None -> None in
  if depth <= 0 then best0 else
  List.fold_left (fun acc (key,label,f,strict) ->
      match bridge_cert_rel_hi tbl target (label,f,strict) with
      | None -> acc
      | Some rest ->
          let inner = bridge_cert_hi eq (depth - 1) tbl
              (List.filter (fun (key',_,_,_) -> not (eq key' key)) rels) rest in
          (match inner with
           | None -> acc
           | Some(v,pr) ->
               let v = bridge_cert_tighten_hi intform strict v in
               (match acc with
                | None -> Some(v, label :: pr)
                | Some(v0,_) ->
                    if Num.lt_num v v0 then Some(v, label :: pr) else acc)))
    best0 rels;;

let bridge_cert_lo eq depth tbl rels target =
  match bridge_cert_hi eq depth tbl rels (bridge_lf_neg target) with
  | None -> None
  | Some(v,pr) -> Some(Num.minus_num v, pr);;
(* END BRIDGE_CERT_STANDALONE *)

(* the HOL-facing reader: parse one integer hypothesis into an atom key and
   the exact integer bounds on that atom, then attach the hypothesis as the
   premise of each bound. *)
let bridge_cert_bound th =
  match bridge_cert_atom_ineq th with
  | None -> None
  | Some (u,k,c,strict) ->
      let tag = function
        | None -> None
        | Some (v,s) -> Some (v,s,th) in
      (match bridge_cert_bound_core k c strict with
       | None, None -> None
       | lo, hi -> Some (u, tag lo, tag hi));;

let bridge_cert_uniq ths =
  List.rev (List.fold_left (fun acc th ->
      if List.exists (fun u -> aconv (concl u) (concl th)) acc then acc
      else th :: acc) [] ths);;

(* `row' = kjx * row - kx * rowj' cancels atom `x'; every weight is an
   integer, so the combination is an exact equation and not a relaxation. *)
let bridge_cert_elim (combo,row) (thj,rowj) x =
  let kx = bridge_lf_coeff_in x row and kjx = bridge_lf_coeff_in x rowj in
  if Num.eq_num kjx num_0 then None else
  let row' = bridge_lf_add (bridge_lf_scale kjx row)
                           (bridge_lf_scale (Num.minus_num kx) rowj) in
  let combo' = List.map (fun (th,w) -> (th, Num.mult_num kjx w)) combo
               @ [(thj, Num.minus_num kx)] in
  Some (combo', row');;

(* `(B, n)' from the coefficient multiset of the carrier row, or `None' when
   the magnitudes are not the geometric limb weights (the shape does not
   match, and the caller keeps the old route). *)
let bridge_cert_shape v row =
  let k = bridge_lf_coeff_in v row in
  let mags = List.map (fun (_,c) -> Num.abs_num c) (fst row) in
  let big = List.filter (fun x -> Num.lt_num num_1 x) mags in
  match big with
  | [] -> None
  | b0::rest ->
      let b = List.fold_left (fun a x -> if Num.lt_num x a then x else a) b0 rest in
      let km = Num.abs_num k in
      let rec pow p n =
        if Num.lt_num km p then None
        else if Num.eq_num km p then Some n
        else pow (Num.mult_num p b) (n + 1) in
      (match pow b 1 with
       | None -> None
       | Some n ->
           let rec ispow x =
             if Num.eq_num x num_1 then true
             else if Num.lt_num num_1 x && Num.eq_num (Num.mod_num x b) num_0
             then ispow (Num.div_num x b)
             else false in
           if n > 1 && List.for_all ispow mags then Some (b,n) else None);;

(* ------------------------------------------------------------------------- *)
(* 6c.3c Canonical-row replay of the carry certificate (XXX.D).               *)
(*                                                                           *)
(* The IX.99 certificate decides the carrier numerically and then closes with *)
(* one `INT_ARITH' over the aggregate and the bounds.  The aggregate is a     *)
(* wide sparse equation with 256-bit limb coefficients, and normalising it on *)
(* every fire costs ~30K inferences.  Here the numeric search first picks the *)
(* aggregate combination (one row, or a weighted combination of rows); a       *)
(* canonical *kit* for that combination -- `hL', the split of the conclusion,  *)
(* and for a positive carrier `hid', the sign flip -- is derived once and      *)
(* cached by the conclusion (`aconv'), so a repeated fire only rebuilds the    *)
(* cheap derived-rule steps.  Each fire then bounds the carrier equation's     *)
(* target by scaling the per-atom literal bounds and the relational hypotheses *)
(* along the same integer combination the numeric search found, and adds them. *)
(* Every step is a derived rule (`INT_LE_LMUL', `INT_LE_NEG2', `INT_LE_ADD2',  *)
(* `AP_TERM', `MK_COMB', `TRANS', `EQ_MP'); no axiom is added.  A shape or    *)
(* value mismatch returns `None' and the caller keeps the IX.99 `INT_ARITH'    *)
(* path, unchanged.                                                           *)
(* ------------------------------------------------------------------------- *)

let bridge_cert_sub_tm = `(-):int->int->int`
and bridge_cert_lt_tm = `(<):int->int->bool`;;

(* `&0 <= &k' for a positive numeral `k' *)
let bridge_cert_pos_le k = ISPEC (mk_numeral k) INT_POS;;

(* a term that is `&(val ..)' or `&(bitval ..)': an integer-valued atom whose
   bounds are the ones the range hypotheses state. *)
let bridge_cert_lit_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false;;

(* one-sided literal bounds stated by an ordinary hypothesis, in non-strict
   form `atom <= lit' or `lit <= atom':
   `(atom, is_upper, value, lit, build)' where `build ()' is the theorem.  The
   theorem is built only if the replay actually uses this bound; a strict bound
   is moved to the exact integer endpoint when it is built. *)
let bridge_cert_lit_bounds th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) ->
      if bridge_cert_lit_atom a then
        (match bridge_lf_num b with
         | Some k -> [(a, true, k, b, (fun () -> th))]
         | None -> [])
      else if bridge_cert_lit_atom b then
        (match bridge_lf_num a with
         | Some k -> [(b, false, k, a, (fun () -> th))]
         | None -> [])
      else []
  | Comb(Comb(Const("int_lt",_),a),b) ->
      let one = bridge_int_lit num_1 in
      if bridge_cert_lit_atom a then
        (match bridge_lf_num b with
         | Some k ->
             let k' = Num.sub_num k num_1 in
             [(a, true, k', bridge_int_lit k',
               (fun () ->
                  let h1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
                  let h2 = EQ_MP (SYM (ISPECL [a;b;one] INT_LE_SUB_LADD)) h1 in
                  CONV_RULE (RAND_CONV INT_REDUCE_CONV) h2))]
         | None -> [])
      else if bridge_cert_lit_atom b then
        (match bridge_lf_num a with
         | Some k ->
             let k' = Num.add_num k num_1 in
             [(b, false, k', bridge_int_lit k',
               (fun () ->
                  let h1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
                  CONV_RULE (LAND_CONV INT_REDUCE_CONV) h1))]
         | None -> [])
      else []
  | _ -> [];;

let bridge_cert_lookup a tbl =
  match List.find_opt (fun (u,_) -> aconv u a) tbl with
  | Some (_,e) -> Some e
  | None -> None;;

let bridge_cert_update a e tbl =
  (a,e) :: List.filter (fun (u,_) -> not (aconv u a)) tbl;;

let bridge_cert_lit_join_lo a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,_,_),Some(v2,_,_) -> if Num.lt_num v1 v2 then b else a;;

let bridge_cert_lit_join_hi a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,_,_),Some(v2,_,_) -> if Num.lt_num v1 v2 then a else b;;

(* per atom `(lower, upper)', each bound `(value, literal term, theorem)' and
   the theorem in non-strict literal form; the tighter of two wins. *)
let bridge_cert_lit_table all_hyps =
  List.fold_left (fun tbl th ->
      List.fold_left (fun tbl (a,is_upper,v,lit,build) ->
          let (lo,hi) = match bridge_cert_lookup a tbl with
            | Some p -> p | None -> (None,None) in
          let e = if is_upper
                  then (lo, bridge_cert_lit_join_hi hi (Some (v,lit,build)))
                  else (bridge_cert_lit_join_lo lo (Some (v,lit,build)), hi) in
          bridge_cert_update a e tbl)
        tbl (bridge_cert_lit_bounds th)) [] all_hyps;;

(* the numeric upper bound of `form' from the literal table, if every atom has
   the bound its sign needs. *)
let bridge_cert_leaf_value tbl (xs,c) =
  try
    let out = List.fold_left (fun acc (x,k) ->
        if Num.eq_num k num_0 then acc else
        let bnd = match bridge_cert_lookup x tbl with
          | Some (lo,hi) -> if Num.lt_num num_0 k then hi else lo
          | None -> None in
        match bnd with
        | Some (v,_,_) -> Num.add_num acc (Num.mult_num k v)
        | None -> raise Exit) c xs in
    Some out
  with Exit -> None;;

(* build `target <= U' by scaling each atom's literal bound by its signed
   coefficient and adding the theorems in the canonical order.  The tracked lhs
   is exactly `bridge_lf_term form' in the leaf case. *)
let bridge_cert_leaf_upper tbl form =
  let (xs,c) = form in
  try
    let build (x,k) =
      if Num.eq_num k num_0 then None
      else if Num.lt_num num_0 k then
        (match bridge_cert_lookup x tbl with
         | Some (_, Some (v,lit,build)) ->
             let h = build () in
             if Num.eq_num k num_1 then Some (0, h, x, lit)
             else
               let litk = bridge_int_lit k in
               let h' = MP (ISPECL [litk;x;lit] INT_LE_LMUL)
                   (CONJ (bridge_cert_pos_le k) h) in
               let h' = CONV_RULE (RAND_CONV INT_REDUCE_CONV) h' in
               Some (0, h', mk_binop bridge_int_mul_tm litk x, rand (concl h'))
         | _ -> raise Exit)
      else
        (match bridge_cert_lookup x tbl with
         | Some (Some (v,lit,build), _) ->
             let h = build () in
             let ak = Num.abs_num k in
             let litak = bridge_int_lit ak in
             let hs = MP (ISPECL [litak;lit;x] INT_LE_LMUL)
                 (CONJ (bridge_cert_pos_le ak) h) in
             let hn = EQ_MP (SYM (ISPECL [mk_binop bridge_int_mul_tm litak x;
                                     mk_binop bridge_int_mul_tm litak lit]
                             INT_LE_NEG2)) hs in
             let hn = REWRITE_RULE[INT_NEG_LMUL] hn in
             let hn = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hn in
             Some (0, hn, mk_binop bridge_int_mul_tm (bridge_int_lit k) x,
                   rand (concl hn))
         | _ -> raise Exit) in
    let rec collect acc = function
      | [] -> List.rev acc
      | None :: rest -> collect acc rest
      | Some i :: rest -> collect (i :: acc) rest in
    let items = collect [] (List.map build xs) in
    let items = if Num.eq_num c num_0 then items
      else items @ [(0, ISPEC (bridge_int_lit c) INT_LE_REFL,
                     bridge_int_lit c, bridge_int_lit c)] in
    match items with
    | [] ->
        let lit = bridge_int_lit num_0 in
        if aconv (bridge_lf_term form) lit
        then Some (num_0, 0, ISPEC lit INT_LE_REFL, lit, lit, [])
        else None
    | (_,h0,t0,r0)::rest ->
        let (h,t,r,value,steps) =
          List.fold_left (fun (h,t,r,v,st) (_,h2,t2,r2) ->
              let h' = MP (ISPECL [t;r;t2;r2] INT_LE_ADD2) (CONJ h h2) in
              (h', mk_binop bridge_int_add_tm t t2,
                   mk_binop bridge_int_add_tm r r2, Num.add_num v
                     (match bridge_lf_num r2 with
                      | Some w -> w
                      | None -> raise Exit), st + 1))
            (h0,t0,r0, (match bridge_lf_num r0 with
                        | Some w -> w
                        | None -> raise Exit), 0) rest in
        let h = CONV_RULE (RAND_CONV INT_REDUCE_CONV) h in
        Some (value, steps, h, t, rand (concl h), [])
  with Exit -> None;;

(* the canonical carrier equation `|k| * v = target' (a theorem), cached by
   the aggregate's conclusion and carrier so repeated fires reuse it. *)
(* the canonical carrier *kit*: the two ring identities that normalise an
   aggregate's conclusion, `hL' (the split of the conclusion's lhs) and `hid'
   (the sign flip, positive carriers only).  Both are closed theorems that
   depend only on the conclusion, so the cache is keyed on `(conclusion, v)'
   with `aconv'; a repeated fire rebuilds only the cheap derived-rule steps. *)
let bridge_cert_carrier_cache = ref [];;

let bridge_clear_attempt_caches () =
  bridge_aggregate_cache := [];
  bridge_aggregate_context := [];
  bridge_cert_carrier_cache := [];
  blc_intring_cache_reset ();;

let bridge_attempt_depth = ref 0;;

let bridge_attempt_tac (t : tactic) : tactic =
  fun g ->
    incr bridge_attempt_depth;
    (if !bridge_attempt_depth = 1 then bridge_clear_attempt_caches ());
    match t g with
    | result ->
        decr bridge_attempt_depth;
        (if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ());
        result
    | exception exn ->
        decr bridge_attempt_depth;
        (if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ());
        raise exn;;

let bridge_cert_carrier_kit th0 v k =
  let c0 = concl th0 in
  match List.find_opt (fun (c,u,_) -> aconv c c0 && aconv u v)
          !bridge_cert_carrier_cache with
  | Some (_,_,kit) ->
      bridge_slice_note "CARRIER-CANON cache-hit carrier=%s" (string_of_term v);
      Some kit
  | None ->
      (let stage = ref "row" in
       try
         (match bridge_lf_row_of_thm th0 with
         | None -> None
         | Some row0 ->
             let k0 = bridge_lf_coeff_in v row0 in
             if not (Num.eq_num k0 k) then None else
             let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row0),
                      snd row0) in
             let tform = if Num.lt_num k num_0 then a else bridge_lf_neg a in
             let ke = Num.abs_num k in
             let tform_term = bridge_lf_term tform in
             let afull = lhand c0 and rhs = rand c0 in
             let kv_act = bridge_lf_term ([(v,k)], num_0) in
             let a_term = bridge_lf_term a in
             stage := "hL";
             let hL = prove
                 (mk_eq (mk_binop bridge_cert_sub_tm afull rhs,
                         mk_binop bridge_int_add_tm kv_act a_term),
                  CONV_TAC INT_RING) in
             stage := "hid";
             let hid =
               if Num.lt_num k num_0 then None
               else Some (prove
                   (mk_eq (mk_comb (bridge_int_neg_tm, a_term), tform_term),
                    CONV_TAC INT_RING)) in
             bridge_slice_note "CARRIER-CANON build carrier=%s k=%s"
               (string_of_term v) (Num.string_of_num k);
             bridge_cert_carrier_cache :=
               bridge_cache_bounded_cons (c0, v, (ke, tform, hL, hid))
                 !bridge_cert_carrier_cache;
             Some (ke, tform, hL, hid))
       with e ->
         bridge_slice_note "CARRIER-CANON fail carrier=%s at %s: %s"
           (string_of_term v) !stage (Printexc.to_string e);
         None);;

(* assemble `|k| * v = target' for this fire from the cached kit and this
   fire's equation theorem; every step is a derived rule. *)
let bridge_cert_carrier_eq th0 v k row0 (ke,tform,hL,hid) =
  try
    let c0 = concl th0 in
    let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row0),
             snd row0) in
    let afull = lhand c0 and rhs = rand c0 in
    let kv_act = bridge_lf_term ([(v,k)], num_0) in
    let a_term = bridge_lf_term a in
    let zero = bridge_int_lit num_0 in
    let hzero = EQ_MP (SYM (ISPECL [afull;rhs] INT_SUB_0)) th0 in
    let hsum = TRANS (SYM hL) hzero in
    if Num.lt_num k num_0 then
      let hr = CONV_RULE
          (LAND_CONV (REWR_CONV (GSYM INT_ADD_SYM))) hsum in
      let ha = EQ_MP (SYM (ISPECL [a_term;zero;kv_act]
                        INT_EQ_SUB_LADD)) hr in
      let ha = REWRITE_RULE[INT_SUB_LZERO; INT_NEG_LMUL;
                           INT_NEG_NEG] ha in
      Some (ke, tform, SYM ha)
    else
      let hkv = EQ_MP (SYM (ISPECL [kv_act;zero;a_term]
                         INT_EQ_SUB_LADD)) hsum in
      let hkv = REWRITE_RULE[INT_SUB_LZERO] hkv in
      (match hid with
       | Some hid -> Some (ke, tform, TRANS hkv hid)
       | None -> None)
  with e ->
    bridge_slice_note "CARRIER-CANON assemble fail carrier=%s: %s"
      (string_of_term v) (Printexc.to_string e);
    None;;

(* a strict relation `a < b' as the non-strict `a + &1 <= b' with the linear
   form `b - (a + &1)' (the integer endpoint, exactly). *)
let bridge_cert_rel_ns (_,th,f,_) =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) -> Some (th, a, b, f)
  | Comb(Comb(Const("int_lt",_),a),b) ->
      let one = bridge_int_lit num_1 in
      let a1 = mk_binop bridge_int_add_tm a one in
      let th1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
      let f1 = bridge_lf_add f ([], Num.minus_num num_1) in
      Some (th1, a1, b, f1)
  | _ -> None;;

(* the multiplier that turns `f' into part of `target': `alpha < 0' integer
   with `target = alpha * f + rest'. *)
let bridge_cert_rel_alpha target f =
  let (txs,_) = target and (fxs,_) = f in
  let shared = List.filter (fun (x,_) ->
      List.exists (fun (y,_) -> aconv x y) fxs) txs in
  match shared with
  | [] -> None
  | (x0,_)::_ ->
      let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
      if Num.eq_num kf num_0 then None else
      let alpha = Num.div_num k0 kf in
      let prop = List.for_all (fun (x,_) ->
          Num.eq_num (bridge_lf_coeff x txs)
                     (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
      if not prop || not (Num.lt_num alpha num_0)
         || not (Num.is_integer_num alpha) then None else
      Some (alpha, bridge_lf_add target
                      (bridge_lf_neg (bridge_lf_scale alpha f)));;

(* add the scaled relation `alpha * f <= 0' to the inner bound; the accumulated
   lhs is kept as a term and matched to the canonical target once at the top. *)
let bridge_cert_step th a b alpha inner =
  match inner with
  | None -> None
  | Some (v, steps, hinner, tinner, rinner, ws) ->
      let ba = mk_binop bridge_cert_sub_tm b a in
      let h0 = EQ_MP (SYM (ISPECL [b;a] INT_SUB_LE)) th in
      let zero = bridge_int_lit num_0 in
      let m = Num.minus_num alpha in
      let litm = bridge_int_lit m in
      let hsc = MP (ISPECL [litm;zero;ba] INT_LE_LMUL)
                  (CONJ (bridge_cert_pos_le m) h0) in
      let hsc = REWRITE_RULE[INT_MUL_RZERO] hsc in
      let hneg = EQ_MP (SYM (ISPECL [mk_binop bridge_int_mul_tm litm ba; zero]
                          INT_LE_NEG2)) hsc in
      let hneg = REWRITE_RULE[INT_NEG_0; INT_NEG_LMUL] hneg in
      let lhs = mk_binop bridge_int_add_tm
                  (mk_binop bridge_int_mul_tm (bridge_int_lit alpha) ba)
                  tinner in
      let hs = MP (ISPECL [lhand (concl hneg); rand (concl hneg);
                           tinner; rinner] INT_LE_ADD2)
                 (CONJ hneg hinner) in
      let hs = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hs in
      Some (v, steps + 1, hs, lhs, rand (concl hs),
            Num.string_of_num alpha :: ws);;

(* the numeric search of `bridge_cert_hi' over the canonical target, returning
   the value and a closure that replays only the chosen path. *)
let rec bridge_cert_canon_search tbl depth rels target =
  let best =
    match bridge_cert_leaf_value tbl target with
    | Some v -> Some (v, (fun () -> bridge_cert_leaf_upper tbl target))
    | None -> None in
  if depth <= 0 then best else
  List.fold_left (fun acc (th,a,b,f) ->
      match bridge_cert_rel_alpha target f with
      | None -> acc
      | Some (alpha, rest) ->
          let inner = bridge_cert_canon_search tbl (depth - 1)
              (List.filter (fun (u,_,_,_) ->
                   not (aconv (concl u) (concl th))) rels) rest in
          (match inner with
           | None -> acc
           | Some (v, replay) ->
               let replay' () = bridge_cert_step th a b alpha (replay ()) in
               (match acc with
                | None -> Some (v, replay')
                | Some (v0,_) ->
                    if Num.lt_num v v0 then Some (v, replay') else acc)))
    best rels;;

(* the whole constructive certificate: `c = 0' from the canonical carrier
   equation and a scaled bound, or `None' (the caller keeps IX.99). *)
let bridge_cert_replay th0 v base limbs rels all_hyps =
  let stage = ref "row" in
  let fail why =
    bridge_slice_note "REPLAY nomatch %s at %s" why !stage; None in
  try (match bridge_lf_row_of_thm th0 with
    | None -> fail "not-linear"
    | Some row0 ->
        let k = bridge_lf_coeff_in v row0 in
        if Num.eq_num k num_0 then fail "no-carrier" else
        let bn = Num.abs_num k in
        if Num.le_num bn num_1 then fail "small-carrier" else
        (match bridge_cert_carrier_kit th0 v k with
         | None -> fail "carrier"
         | Some kit ->
         (match bridge_cert_carrier_eq th0 v k row0 kit with
         | None -> fail "carrier-eq"
         | Some (ke, tform, ceq) ->
             let ltbl = bridge_cert_lit_table all_hyps in
             let rels_ns = List.filter_map bridge_cert_rel_ns rels in
             stage := "search";
             (match bridge_cert_canon_search ltbl 3 rels_ns tform with
              | None -> fail "no-bound"
              | Some (u, replay) ->
                  if not (Num.lt_num u ke) then fail "weak-bound" else begin
                  stage := "replay";
                  (match replay () with
                   | None -> fail "replay"
                   | Some (vval, steps, hb, lhs, rhs, ws) ->
                       if not (Num.lt_num vval ke) then fail "replay-weak" else
                       let target_term = bridge_lf_term tform in
                       stage := "bridge";
                       let hb =
                         if aconv lhs target_term then hb
                         else
                           let heq = prove (mk_eq (lhs, target_term),
                                            CONV_TAC INT_RING) in
                           CONV_RULE (LAND_CONV (REWR_CONV heq)) hb in
                       stage := "carrier";
                       let hb = CONV_RULE
                           (LAND_CONV (REWR_CONV (SYM ceq))) hb in
                       let kelit = bridge_int_lit ke in
                       let carrier = mk_binop bridge_int_mul_tm kelit v in
                       let zero = bridge_int_lit num_0 in
                       let one = bridge_int_lit num_1 in
                       stage := "ground";
                       let hground = prove
                           (mk_binop bridge_cert_lt_tm rhs kelit,
                            CONV_TAC INT_REDUCE_CONV) in
                       let hlt = MP (ISPECL [carrier;rhs;kelit]
                                       INT_LET_TRANS)
                                   (CONJ hb hground) in
                       let hlt = CONV_RULE
                           (RAND_CONV (REWR_CONV (GSYM INT_MUL_RID))) hlt in
                       stage := "divide";
                       let hpos = prove
                           (mk_binop bridge_cert_lt_tm zero kelit,
                            CONV_TAC INT_REDUCE_CONV) in
                       let hlt1 = EQ_MP
                           (MP (ISPECL [v;one;kelit] INT_LT_LMUL_EQ) hpos)
                           hlt in
                       let hdisc = EQ_MP (ISPECL [v;one] INT_LT_DISCRETE) hlt1 in
                       let hle0 = EQ_MP
                           (SYM (ISPECL [v;one;one] INT_LE_SUB_LADD)) hdisc in
                       let hle0 = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hle0 in
                       stage := "nonneg";
                       let hnonneg =
                         match bridge_cert_lookup v ltbl with
                         | Some (Some (vv,lit,build),_) when
                             Num.eq_num vv num_0 && aconv lit zero -> build ()
                         | _ -> BRIDGE_BOUND_NONNEG v in
                       stage := "antisym";
                       let heq = EQ_MP (ISPECL [v;zero] INT_LE_ANTISYM)
                                   (CONJ hle0 hnonneg) in
                       bridge_slice_note
                         "REPLAY ok base=%s limbs=%d carrier=%s steps=%d bound=%s weights=%s"
                         (Num.string_of_num base) limbs
                         (Num.string_of_num ke) steps (Num.string_of_num vval)
                         (String.concat "," ws);
                       Some heq)
                  end))))
  with e ->
    bridge_slice_note "REPLAY fail stage=%s: %s" !stage
      (Printexc.to_string e);
    None;;

(* the equation theorem of a weighted aggregate combination: each row is
   scaled by its integer weight and the results added.  `AP_TERM'/`MK_COMB'
   are derived rules, so the combination is a certificate and not a solver
   trace. *)
let bridge_cert_combo_eq combo =
  let scale th w =
    if Num.eq_num w num_1 then th
    else AP_TERM (mk_comb (bridge_int_mul_tm, bridge_int_lit w)) th in
  match combo with
  | [] -> None
  | (th,w)::rest ->
      (try
         Some (List.fold_left (fun acc (thj,wj) ->
             let ej = scale thj wj in
             MK_COMB (AP_TERM bridge_int_add_tm acc, ej))
           (scale th w) rest)
       with e ->
         bridge_slice_note "REPLAY combo fail: %s" (Printexc.to_string e);
         None);;

let bridge_carry_certificate aggregates all_hyps v =
  try
    let rows = List.filter_map (fun th ->
        match bridge_lf_row_of_thm th with
        | Some f -> Some (th,f) | None -> None) aggregates in
    let carriers = List.filter (fun (_,f) ->
        not (Num.eq_num (bridge_lf_coeff_in v f) num_0)) rows in
    match carriers with
    | [(th0,row0)] ->
        (match bridge_cert_shape v row0 with
         | None -> None
         | Some (base,limbs) ->
             let tbl = List.fold_left (fun tbl th ->
                 match bridge_cert_bound th with
                 | Some (u,lo,hi) -> bridge_cert_add tbl u lo hi
                 | None -> tbl) [] all_hyps in
             let rels = List.filter_map (fun th ->
                 match concl th with
                 | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
                     (match bridge_lf_of_term a, bridge_lf_of_term b with
                      | Some x, Some y ->
                          let f = bridge_lf_add y (bridge_lf_neg x) in
                          if List.length (fst f) > 1
                          then Some (concl th, th, f, false) else None
                      | _ -> None)
                 | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
                     (match bridge_lf_of_term a, bridge_lf_of_term b with
                      | Some x, Some y ->
                          let f = bridge_lf_add y (bridge_lf_neg x) in
                          if List.length (fst f) > 1
                          then Some (concl th, th, f, true) else None
                      | _ -> None)
                 | _ -> None) all_hyps in
             let nonneg =
               try match List.assoc v tbl with
                 | (Some (_,_,th), _) -> th
                 | _ -> BRIDGE_BOUND_NONNEG v
               with Not_found -> BRIDGE_BOUND_NONNEG v in
             (* XXX.D: the numeric search first picks the aggregate combination
                (one row, or a weighted combination of rows); the constructive
                replay then proves `c = 0' along it.  The IX.99 `INT_ARITH'
                route below is the unchanged fallback. *)
             let trial (combo,row) =
               let k = bridge_lf_coeff_in v row in
               let bn = Num.abs_num k in
               if Num.le_num bn num_1 then None else
               let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row),
                        snd row) in
               let s = bridge_lf_neg a in
               let ok =
                 if Num.lt_num k num_0 then
                   (match bridge_cert_lo (fun a b -> aconv a b) 3 tbl rels s with
                    | Some(u,pr) ->
                        if Num.lt_num (Num.minus_num bn) u then Some pr else None
                    | None -> None)
                 else
                   (match bridge_cert_hi (fun a b -> aconv a b) 3 tbl rels s with
                    | Some(u,pr) ->
                        if Num.lt_num u bn then Some pr else None
                    | None -> None) in
               match ok with
               | None -> None
               | Some pr -> Some (combo, pr) in
             let rec search depth st =
               match trial st with
               | Some r -> Some r
               | None when depth = 0 -> None
               | None ->
                   let (combo,row) = st in
                   let atoms = List.filter_map (fun (t,_) ->
                       if aconv t v then None else Some t) (fst row) in
                   let others = List.filter (fun (th,_) ->
                       not (List.exists (fun u ->
                           aconv (concl u) (concl th)) (List.map fst combo))) rows in
                   let rec try_atoms = function
                     | [] -> None
                     | x::xs ->
                         let rec try_rows = function
                           | [] -> try_atoms xs
                           | (thj,rowj)::rest ->
                               (match bridge_cert_elim (combo,row) (thj,rowj) x with
                                | None -> try_rows rest
                                | Some st' ->
                                    (match search (depth - 1) st' with
                                     | Some r -> Some r
                                     | None -> try_rows rest)) in
                         try_rows others in
                   try_atoms atoms in
             (match search 2 ([th0, num_1], row0) with
              | None -> None
              | Some (combo,pr) ->
                  let eqs = List.map fst combo in
                  let prems = bridge_cert_uniq (eqs @ pr @ [nonneg]) in
                  let goal = mk_eq(v, bridge_int_lit num_0) in
                  let replay_try =
                    match bridge_cert_combo_eq combo with
                    | Some e -> bridge_cert_replay e v base limbs rels all_hyps
                    | None -> None in
                  (match replay_try with
                   | Some th ->
                       bridge_slice_note
                         "ORACLE carry-cert %s = 0 base=%s limbs=%d why=canon-row"
                         (string_of_term v) (Num.string_of_num base) limbs;
                       Some th
                   | None ->
                  let th = blc_prove_imps "bridge_carry_certificate" prems goal in
                  let th = List.fold_left (fun acc h -> MP acc h) th prems in
                  bridge_slice_note
                    "ORACLE carry-cert %s = 0 base=%s limbs=%d premises=%d"
                    (string_of_term v) (Num.string_of_num base) limbs
                    (List.length prems);
                  Some th)))
    | _ -> None
  with e ->
    bridge_slice_note "ORACLE carry-cert %s failed: %s"
      (string_of_term v) (Printexc.to_string e);
    None;;

let bridge_aggregate_facts ?(band_only=false) aggregates all_hyps =
  (* a top-level disjunction cannot be an antecedent of a linear-arithmetic
     goal (the prover would have to case-split); the branch splitter has
     already produced the conjunctive branches, so one is dropped here.  The
     per-limb equations are dropped too: the aggregate already states their
     sum, and keeping both multiplies the prover's elimination steps. *)
  let is_int_eq th =
    match concl th with
    | Comb(Comb(Const("=",_),a),b) -> type_of a = `:int`
    | _ -> false in
  let conjunctive th =
    match concl th with
    | Comb(Comb(Const("\\/",_),_),_) -> false
    | _ -> true in
  let side_hyps =
    List.filter
      (fun th -> conjunctive th &&
                 (not (is_int_eq th) || not (bridge_int_eq_has_carry th)))
      all_hyps in
  (* `&(bitval b)' is a natural number, so `< &1' is `= &0'.  The `bitval'
     case split is what supplies the two possible values; the strict bound
     itself is proved by linear arithmetic from the aggregate. *)
  let lt_tm = `int_lt` in
  let carriers = bridge_aggregate_carriers aggregates in
  bridge_slice_note "ORACLE aggregate-carriers=%d [%s]"
    (List.length carriers)
    (String.concat "," (List.map (fun (v,_) -> string_of_term v) carriers));
  (* XXIII.B1: a carrier's fact is implied by the aggregate(s) that mention it;
     the rest are logically inert.  IX.86 measured 477,376 inferences on `add'
     (93.2% of the 512,129 regression) from handing one inert aggregate to this
     proof.  `sub''s correction borrow is decided by both the raw and the
     corrected aggregate, so a failed fast path retries the full list and the
     result is unchanged whenever the fast path is wrong. *)
  let aggs_mentioning v =
    List.filter (fun th ->
        match bridge_lf_row_of_thm th with
        | Some f -> List.exists (fun t -> aconv t v) (bridge_lf_vars f)
        | None -> false) aggregates in
  let premise_sets v =
    let local = aggs_mentioning v in
    if local = [] || List.length local >= List.length aggregates then
      [aggregates @ side_hyps]
    else [local @ side_hyps; aggregates @ side_hyps] in
  (* XXVIII.C5: a fact with the same conclusion may already be an antecedent.
     The pre-split hoist (`BRIDGE_HOIST_AGG_FACTS_TAC`) assumes the branch-
     independent facts, so every branch inherits them; re-proving one is pure
     repetition (measured: 1,511,696 inferences on `neg', XXVIII.C4).  The
     match is `aconv' on the equation `v = &0' / `v = &1' and only against a
     hypothesis already in scope, so reusing it assumes nothing new.  No match
     is the old behaviour: the per-branch proof below still runs. *)
  let assumed v =
    List.find_opt (fun th ->
        match concl th with
        | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
            aconv a v &&
            (aconv b (bridge_int_lit num_0) ||
             aconv b (bridge_int_lit num_1))
        | _ -> false) all_hyps in
  let prove_zero_lt v =
    let attempt premises =
      let th = blc_prove_imps "bridge_aggregate_band" premises
                 (mk_binop lt_tm v (bridge_int_lit num_1)) in
      let th = List.fold_left (fun acc h -> MP acc h) th premises in
      let b = rand (rand v) in
      let th2 = prove(mk_imp (concl th, mk_eq(v, bridge_int_lit num_0)),
                      ASM_CASES_TAC b THEN
                      ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
                      CONV_TAC INT_REDUCE_CONV) in
      MP th2 th in
    let rec go = function
      | [] -> None
      | p :: rest ->
          (try Some (attempt p)
           with e ->
             bridge_slice_note "ORACLE agg-band %s failed (%d premises): %s"
               (string_of_term v) (List.length p) (Printexc.to_string e);
             go rest) in
    go (premise_sets v) in
  let prove_fact v k =
    let attempt premises =
      let th = blc_prove_imps "bridge_aggregate_fact" premises
                 (mk_eq(v, bridge_int_lit k)) in
      List.fold_left (fun acc h -> MP acc h) th premises in
    let rec go = function
      | [] -> None
      | p :: rest -> (try Some (attempt p) with _ -> go rest) in
    go (premise_sets v) in
  List.filter_map (fun carrier ->
      let v = fst carrier in
      match assumed v with
      | Some th ->
          bridge_slice_note "ORACLE fact %s reused why=antecedent"
            (string_of_term v);
          bridge_slice_note "LEVER carry-certificate result=antecedent";
          Some th
      | None ->
      (match bridge_carry_certificate aggregates all_hyps v with
       | Some th ->
           bridge_slice_note "ORACLE fact %s = 0 why=carry-cert"
             (string_of_term v);
           bridge_slice_note "LEVER carry-certificate result=checked";
           Some th
       | None ->
      match prove_zero_lt v with
      | Some th ->
          bridge_slice_note "ORACLE fact %s = 0 why=aggregate-band"
            (string_of_term v);
          bridge_slice_note "LEVER carry-certificate result=aggregate-band";
          Some th
      | None ->
          (* `band_only': the pre-split hoist uses this.  A carrier the
             aggregate-band route cannot decide is left to the per-branch
             proof; the `v = 0' / `v = 1' searches are kept for the oracle
             fallback, where they are measured to be the cheap route in the
             branches that need them. *)
          if band_only then begin
            bridge_slice_note
              "LEVER carry-certificate result=undetermined reason=band-only";
            None
          end else
          (match prove_fact v num_0 with
           | Some th ->
               bridge_slice_note "ORACLE fact %s = 0 why=aggregate"
                 (string_of_term v);
               bridge_slice_note "LEVER carry-certificate result=aggregate";
               Some th
           | None ->
               (match prove_fact v num_1 with
                | Some th ->
                    bridge_slice_note "ORACLE fact %s = 1 why=aggregate"
                      (string_of_term v);
                    bridge_slice_note "LEVER carry-certificate result=aggregate";
                    Some th
                | None ->
                    bridge_slice_note "ORACLE undetermined %s why=aggregate"
                      (string_of_term v);
                    bridge_slice_note
                      "LEVER carry-certificate result=undetermined reason=relaxation";
                    None)))) carriers;;

(* ------------------------------------------------------------------------- *)
(* 6c.4 The close.                                                            *)
(* ------------------------------------------------------------------------- *)

let bridge_int_hyps asl =
  List.filter (fun (_,th) ->
      let t = concl th in
      List.exists (fun u -> match u with
          | Comb(Const("int_of_num",_),_) -> true | _ -> false)
        (find_terms (fun _ -> true) t)) asl;;

(* XXVIII.C5: hoist the branch-independent part of the aggregate fact phase.

   `BRIDGE_ORACLE_TAC' builds the chain aggregate and decides each carry from
   the aggregate and the integer hypotheses in scope.  A conditional split only
   *adds* hypotheses, and the chain equations are present before the split, so a
   fact proved there from the global context holds in every branch; the
   measured cost of proving it per branch was 1,511,696 inferences on
   `arm.bignum_neg_p25519' (XXVIII.C4), the same `&(bitval carry_s12) = &0'
   ten times.

   The tactic runs at each `BRIDGE_ALGEBRA_TAC' entry, after the first
   normalisation and before `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC', so it is a
   per-branch fallback for any goal that did not inherit the fact (XXX.C).  The
   entry route `BRIDGE_FINISH_KEEP_ALG_TAC' also applies it once, above its own
   written-value split: the chain equations only exist after the assumptions are
   converted to the integer fragment, so the entry route runs that conversion
   first, then the hoist, then the split.  On `neg' the branch-independent
   aggregate is single-carrier and the fact is therefore proved once per theorem
   and inherited by every branch.  On `add'/`sub' the pre-split aggregate set
   mentions two structural carriers (the add chain and the sub borrow chain of
   the untaken conditional branch), so the single-carrier gate skips the entry
   hoist and the per-branch fallback is unchanged.  The range bounds
   that `BRIDGE_ATOM_BOUNDS_TAC' would supply run after the split, so they are
   *constructed* here as closed theorems: proving a bound on `&(val w)' or
   `&(bitval b)' needs no hypothesis.

   Each fact it proves is *assumed*, so every branch inherits it and
   `BRIDGE_ORACLE_TAC' reuses it (see `assumed' in `bridge_aggregate_facts')
   instead of proving it again.  The hoist is limited to the single-carrier case
   and to the aggregate-band route: attempting a carrier the global context
   leaves undecided costs more than the per-branch proofs it replaces (measured
   on `add' and `sub').  If no aggregate is found, nothing is decided, or
   anything raises, the goal is returned unchanged: the per-branch proof remains
   the fallback and current behaviour is preserved.  A hoisted fact is proved
   before any branch assumption exists, so reusing it assumes nothing a branch
   does not already carry, and the kernel checks every step. *)
let BRIDGE_HOIST_AGG_FACTS_TAC : tactic =
  fun (asl,w) ->
    try
      let eqs = List.filter_map (fun (_,th) ->
          match bridge_lf_row_of_thm th with
          | Some f -> Some (th,f) | None -> None) asl in
      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggs = bridge_aggregates eqs in
      let carriers = bridge_aggregate_carriers aggs in
      (* Only the single-carrier (final-carry) case is hoisted.  With two
         carriers the second one is left undecided by the global context and
         the failed band/`v = k' attempts cost more than the per-branch proofs
         they replace (measured on `arm.bignum_add_p25519': +488528
         inferences).  A skip is exactly the old route. *)
      if List.length carriers <> 1 then begin
        bridge_slice_note "HOIST skip eqs=%d aggregates=%d carriers=%d"
          (List.length eqs) (List.length aggs) (List.length carriers);
        bridge_slice_note "LEVER hoist result=skipped reason=multi-carrier";
        ALL_TAC (asl,w)
      end else
      let hyps =
        List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      (* XXVIII.C5 probe: the non-branch bounds.  `BRIDGE_ATOM_BOUNDS_TAC' runs
         after the split, so they are not hypotheses yet; they are closed
         theorems of the word types and are proved here, not assumed. *)
      let atoms =
        setify (List.concat
          (map (fun th -> BRIDGE_INT_ATOMS (concl th)) (aggs @ hyps))) in
      let bounds =
        List.concat (map (fun t ->
            match t with
            | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
                [BRIDGE_BOUND_BITVAL_HI t; BRIDGE_BOUND_NONNEG t]
            | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) ->
                [BRIDGE_BOUND_VAL_HI (rand (rand t)); BRIDGE_BOUND_NONNEG t]
            | _ -> []) atoms) in
      let facts = bridge_aggregate_facts ~band_only:true aggs (bounds @ hyps) in
      if facts = [] then begin
        bridge_slice_note "HOIST none eqs=%d aggregates=%d hyps=%d bounds=%d"
          (List.length eqs) (List.length aggs) (List.length hyps)
          (List.length bounds);
        bridge_slice_note "LEVER hoist result=skipped reason=no-facts";
        ALL_TAC (asl,w)
      end else begin
        bridge_slice_note "HOIST aggregates=%d hyps=%d bounds=%d facts=%d"
          (List.length aggs) (List.length hyps) (List.length bounds)
          (List.length facts);
        bridge_slice_note "LEVER hoist result=checked facts=%d"
          (List.length facts);
        EVERY (map ASSUME_TAC facts) (asl,w)
      end
    with e ->
      bridge_slice_note "HOIST failed: %s" (Printexc.to_string e);
      bridge_slice_note "LEVER hoist result=skipped reason=failed";
      ALL_TAC (asl,w);;

(* A hypothesis that is only a one-sided bound on one atom (`&0 <= x',   *)
(* `x < &B', `x <= &1', or the same with the atom on the right) is not     *)
(* needed once the oracle has decided that atom; the *relational* ones     *)
(* (`p <= M + N', `M + N < &2 EXP 256', `m < p', a negated comparison) are *)
(* what distinguish the branches.  Keeping the 50-odd bounds in the final  *)
(* call is what exhausted the stack in IX.70, so they are dropped here.   *)
let bridge_lf_is_literal (xs,_) = xs = [];;
let bridge_lf_is_atomic (xs,_) =
  List.length xs = 1 &&
  (Num.eq_num (snd (List.hd xs)) num_1 ||
   Num.eq_num (snd (List.hd xs)) (Num.minus_num num_1));;

let bridge_lf_of_concl t =
  match t with
  | Comb(Comb(Const("int_le",_),a),b)
  | Comb(Comb(Const("int_lt",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(x, y)
       | _ -> None)
  | _ -> None;;

let bridge_is_direct_bound th =
  match bridge_lf_of_concl (concl th) with
  | Some (x, y) ->
      (bridge_lf_is_atomic x && bridge_lf_is_literal y) ||
      (bridge_lf_is_atomic y && bridge_lf_is_literal x)
  | None -> false;;

let bridge_close_hyps asl =
  List.filter (fun (_,th) -> not (bridge_is_direct_bound th))
    (bridge_int_hyps asl);;

(* ------------------------------------------------------------------------- *)
(* 6c.9 XXVII.B11: sparse Farkas refutation of the relational slice.          *)
(*                                                                           *)
(* The arithmetic branches left after the order/identity routes are still    *)
(* *refutations*: the implicit non-negativity of every `&(val ...)' /          *)
(* `&(bitval ...)' atom (a type fact, `INT_POS', which `INT_ARITH' also uses) *)
(* is enough to make a handful of the relational hypotheses jointly          *)
(* inconsistent.  `INT_ARITH' finds this but pays a rational elimination     *)
(* over the two enormous chain aggregates; the certificate itself is a        *)
(* non-negative integer combination of at most three relational facts that    *)
(* reduces to a negative constant.  This block detects such a certificate on  *)
(* the sparse linear forms alone (`Num' arithmetic), so a no-match spends no  *)
(* kernel inference; the kernel rules run only for the support finally        *)
(* chosen.  Everything is a derived rule and the final identity is an         *)
(* `INT_RING' normalisation, so a wrong guess is a `None' that falls through   *)
(* to the existing slim/full close -- never an unsound theorem.               *)
(*                                                                           *)
(* Strict comparisons are tightened to `x + &1 <= y' (`INT_LT_DISCRETE'), so  *)
(* every premise becomes `&0 <= P' for a linear term `P'.  The `&(val ...)'   *)
(* atoms are then cancelled with `&0 <= &(val ...)' (`INT_POS') scaled by the  *)
(* negated residual coefficient.  A support is accepted only when the summed  *)
(* constant `c' is negative, which refutes the branch.                        *)
(* ------------------------------------------------------------------------- *)

let bridge_int_sub_tm = `(-):int->int->int`
and bridge_int_lt_tm = `(<):int->int->bool`
and bridge_int_zero_tm = `&0:int`;;

let bridge_is_val_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), _)) -> true
  | _ -> false;;

(* a relation is `(tag, a, b)' with tag 0=`a <= b', 1=`a < b',
   2=`~(a <= b)', 3=`~(a < b)'; the positive term `P' with `&0 <= P' is
   `b - a', `b - (a + &1)', `a - (b + &1)', `a - b' respectively *)
let bridge_farkas_shape_of_thm th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) -> Some (0, a, b)
  | Comb(Comb(Const("int_lt",_),a),b) -> Some (1, a, b)
  | Comb(Const("~",_), p) ->
      (match p with
       | Comb(Comb(Const("int_le",_),a),b) -> Some (2, a, b)
       | Comb(Comb(Const("int_lt",_),a),b) -> Some (3, a, b)
       | _ -> None)
  | _ -> None;;

let bridge_int_succ a = mk_binop bridge_int_add_tm a (bridge_int_lit num_1);;

(* the positive term `P' with `&0 <= P', built without spending an inference *)
let bridge_farkas_pos_of_shape (tag, a, b) =
  if tag = 0 then mk_binop bridge_int_sub_tm b a
  else if tag = 1 then mk_binop bridge_int_sub_tm b (bridge_int_succ a)
  else if tag = 2 then mk_binop bridge_int_sub_tm a (bridge_int_succ b)
  else mk_binop bridge_int_sub_tm a b;;

(* and the matching kernel theorem `|- &0 <= P' (built only for a chosen fact) *)
let bridge_farkas_pos_thm th (tag, a, b) =
  if tag = 0 then EQ_MP (SYM (ISPECL [b;a] INT_SUB_LE)) th
  else if tag = 1 then
    let th' = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
    EQ_MP (SYM (ISPECL [b; bridge_int_succ a] INT_SUB_LE)) th'
  else if tag = 2 then
    let th' = EQ_MP (ISPECL [a;b] INT_NOT_LE) th in
    let th'' = EQ_MP (ISPECL [b;a] INT_LT_DISCRETE) th' in
    EQ_MP (SYM (ISPECL [a; bridge_int_succ b] INT_SUB_LE)) th''
  else
    let th' = EQ_MP (ISPECL [a;b] INT_NOT_LT) th in
    EQ_MP (SYM (ISPECL [a;b] INT_SUB_LE)) th';;

let bridge_pos_of_num k =
  ISPEC (mk_numeral (Num.abs_num k)) INT_POS;;

(* scale `&0 <= P' by a positive integer `k' *)
let bridge_farkas_scale_le th k pos =
  if Num.eq_num k num_1 then (th, pos)
  else
    let ktm = bridge_int_lit k in
    let prod = mk_binop bridge_int_mul_tm ktm pos in
    (MP (ISPECL [ktm;pos] INT_LE_MUL) (CONJ (bridge_pos_of_num k) th), prod);;

(* `&0 <= &k * atom' for a `&(val ..)' / `&(bitval ..)' atom *)
let bridge_nonneg_atom_thm k atom =
  let ktm = bridge_int_lit k in
  let posatom =
    match atom with
    | Comb(Const("int_of_num",_), nm) -> ISPEC nm INT_POS
    | _ -> failwith "farkas: atom is not int_of_num" in
  let prod = mk_binop bridge_int_mul_tm ktm atom in
  (MP (ISPECL [ktm;atom] INT_LE_MUL) (CONJ (bridge_pos_of_num k) posatom), prod);;

let bridge_add_le th1 t1 th2 t2 =
  (MP (ISPECL [t1;t2] INT_LE_ADD) (CONJ th1 th2),
   mk_binop bridge_int_add_tm t1 t2);;

let bridge_close_hyps asl =
  List.filter (fun (_,th) -> not (bridge_is_direct_bound th))
    (bridge_int_hyps asl);;

let BRIDGE_ORACLE_TAC : tactic =
  fun (asl,w) ->
    try
      let keep =
        match bridge_lf_of_term (lhand w), bridge_lf_of_term (rand w) with
        | Some l, Some r -> bridge_lf_atoms (bridge_lf_add l (bridge_lf_neg r))
        | _ -> failwith "BRIDGE_ORACLE_TAC: goal is not linear" in
      let eqs = List.filter_map (fun (th) ->
          match bridge_lf_row_of_thm th with
          | Some f -> Some(th, f) | None -> None) (map snd asl) in
      let rows = List.mapi (fun i (th,f) -> (i, [th], f)) eqs in
      let (defs, resids) = bridge_gauss_jordan keep rows in
      List.iter (fun (v,_,form) ->
          bridge_slice_note "ORACLE def %s : %s"
            (string_of_term v) (string_of_term (bridge_lf_eq form))) defs;
      let ineqs = bridge_lf_ineqs asl in
      (* the aggregate decides the top carry; the fact is proved from these *)
      let all_hyps = List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      let facts = bridge_oracle_facts defs ineqs all_hyps in
      (* XIX.C1: build the chain aggregates from the per-limb equations, by the
         same weighted sum the human proof performs.  This is *not* a larger
         `INT_ARITH' call; it is a constructed theorem, and its weights are the
         certificate. *)
      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggregates = bridge_aggregates eqs in
      let agg_facts = bridge_aggregate_facts aggregates all_hyps in
      let facts = facts @ agg_facts in
      bridge_slice_note "ORACLE system defs=%d residual=%d facts=%d aggregates=%d"
        (List.length defs) (List.length resids) (List.length facts)
        (List.length aggregates);
      let facts' = facts in
      (* The close set (XIX.C1/C2): the two *constructed chain aggregates* — the
         raw one is `M + N = W + B^n * c_n', the corrected one is
         `W_cor = W + (B^n - p)' — the emitted fact, and the *bounds* (each
         `&(val w)' in [0, 2^dimindex), each `&(bitval b)' in [0,1]) together
         with the relational hypotheses.  The bounds are not decoration: the
         corrected aggregate plus `W_cor < B^n' is what turns `p <= M+N' into a
         contradiction.  The Gauss-Jordan carry definitions and the residual
         are still excluded — they carry accumulated `B^n' coefficients and are
         what drove IX.78's equality elimination into coefficient blow-up.
         Every antecedent is already in flat canonical form (the IX.78 probe:
         59 flat hypotheses close in 0.205 s, the nested form exhausted 12 GB). *)
      let is_int_eq th =
        match concl th with
        | Comb(Comb(Const("=",_),a),b) -> type_of a = `:int`
        | _ -> false in
      let is_disj th =
        match concl th with
        | Comb(Comb(Const("\\/",_),_),_) -> true
        | _ -> false in
      let side_hyps =
        List.filter (fun th -> not (is_int_eq th) && not (is_disj th)) all_hyps in
      (* non-chain integer equalities (folded zero tests, the top-bit mask
         relation) are branch facts; see `bridge_int_eq_has_carry'. *)
      let extra_eqs =
        List.filter (fun th -> is_int_eq th && not (bridge_int_eq_has_carry th))
          all_hyps in
      bridge_slice_note "ORACLE extra-eqs=%d [%s]" (List.length extra_eqs)
        (String.concat " | " (List.map (fun th ->
             let s = string_of_term (concl th) in
             if String.length s > 100 then String.sub s 0 100 ^ "..." else s)
           extra_eqs));
      let ants = aggregates @ facts' @ side_hyps @ extra_eqs in
      let w_eq = bridge_flat_conv w in
      let w' = rand (concl w_eq) in
      bridge_slice_note "ORACLE close ants=%d size=%d"
        (List.length ants)
        (List.fold_left (fun a th -> a + bridge_term_size (concl th)) 0 ants);
      (* XXIII.G: propositional-refutation fast path (IX.93).
         A branch splitter can leave both a conjunction `P' and its
         AC-equivalent negation `~Q' among the antecedents, so the branch is
         propositionally inconsistent and the whole arithmetic close is
         unnecessary.  `EQ_MP (CONJ_ACI_RULE (mk_eq(P,Q))) pth' transports `P'
         to `Q', `MP (NOT_ELIM nth)' yields `F', and `CONTR w'' closes the
         flattened goal; the final `EQ_MP (SYM w_eq)' applies it to `w'.  On
         `neg' branches this is ~500x cheaper than the full close (108
         inferences vs ~50,000; IX.93).  Try it first on every branch; a
         failed match falls through to the slim and full closes unchanged.
         Only a `Failure' from CONJ_ACI_RULE (P, Q not AC-equivalent) is an
         expected no-match; a Failure from the later steps is an implementation
         error and is re-raised (XXVI.A3). *)
      let bridge_is_conj t =
        match t with Comb(Comb(Const("/\\",_),_),_) -> true | _ -> false in
      let conj_ants =
        List.filter_map (fun th ->
            let t = concl th in
            if bridge_is_conj t then Some (th, t) else None) ants in
      let neg_ants =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Const("~",_),q) when bridge_is_conj q -> Some (th, q)
            | _ -> None) ants in
      let prop_closed =
        let rec first_neg pth p ns =
          match ns with
          | [] -> None
          | (nth, q) :: rest ->
              let ac =
                (try Some (CONJ_ACI_RULE (mk_eq (p, q)))
                 with Failure _ -> None) in
              (match ac with
               | None -> first_neg pth p rest
               | Some ac ->
                   let pq = EQ_MP ac pth in
                   let fth = MP (NOT_ELIM nth) pq in
                   let gth = CONTR w' fth in
                   Some (EQ_MP (SYM w_eq) gth)) in
        let rec first_pos ps =
          match ps with
          | [] -> None
          | (pth, p) :: rest ->
              (match first_neg pth p neg_ants with
               | Some closed -> Some closed
               | None -> first_pos rest) in
        first_pos conj_ants in
      match prop_closed with
      | Some closed ->
          bridge_slice_note "ORACLE close prop-refutation ants=%d"
            (List.length ants);
          ACCEPT_TAC closed (asl,w)
      | None ->
      bridge_slice_note "ORACLE close prop-nomatch ants=%d" (List.length ants);
      (* XXIII.G: range-refutation fast path.  A branch can carry both a
         non-negativity bound `&0 <= &(val x)' and an equation that pins the
         same atom below zero, `&(val x) + &k = &0' (or `&(val x) = -- &k')
         with numeral `k > 0'.  The pair is unsatisfiable over the integers and
         the whole arithmetic close is unnecessary.  The proof is a hand chain
         of order rules, not a fresh `INT_ARITH' call: the equation is oriented
         to `v = -- &k' (`INT_EQ_SUB_LADD' plus `INT_SUB_LZERO'), rewriting the
         bound gives `&0 <= -- &k', `INT_REDUCE_CONV' proves the literal
         `-- &k < &0' (the numeral `k' is positive, so its negation is strictly
         negative), and `INT_LET_ANTISYM' closes that pair to `F'.  A failed structural match is a `None', not an
         error; anything that raises inside the proof is an implementation
         error and is re-raised (XXVI.A3). *)
      let is_zero_int t =
        match bridge_lf_num t with
        | Some k -> Num.eq_num k num_0
        | None -> false in
      let val_atom t =
        match t with
        | Comb(Const("int_of_num",_), Comb(Const("val",_), x)) -> Some x
        | _ -> None in
      let range_bounds =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Comb(Const("int_le",_), a), b) when is_zero_int a ->
                (match val_atom b with Some x -> Some (x, th) | None -> None)
            | _ -> None) ants in
      (* Detection must not build proofs: it runs on every branch, and a
         derived theorem constructed here would be paid for even when no
         `&0 <= &(val x)' pairs with the equation.  The normalisation to
         `v = -- &k' is therefore deferred to `refute'. *)
      (* A detected equation is `(atom, k, is_add, add_atom, thm, swap)'.
         `raw = if swap then SYM thm else thm' is `u + &k = &0' when `is_add'
         and `v = -- &k' otherwise; nothing is constructed until a
         non-negativity bound on the same atom is found. *)
      let range_eqs =
        List.filter_map (fun th ->
            let t = concl th in
            if not (is_eq t) || type_of (lhand t) <> `:int` then None else
            let add_of a b swap =
              match a with
              | Comb(Comb(Const("int_add",_), u), kt) ->
                  (match val_atom u, bridge_lf_num kt with
                   | Some x, Some k when Num.lt_num num_0 k && is_zero_int b ->
                       Some (x, k, true, Some u, th, swap)
                   | _ -> None)
              | _ -> None in
            let neg_of a b swap =
              match a with
              | Comb(Const("int_neg",_), kt) ->
                  (match bridge_lf_num kt, val_atom b with
                   | Some k, Some x when Num.lt_num num_0 k ->
                       Some (x, k, false, None, th, swap)
                   | _ -> None)
              | _ -> None in
            let cands =
              [add_of (lhand t) (rand t) false;
               add_of (rand t) (lhand t) true;
               neg_of (lhand t) (rand t) true;
               neg_of (rand t) (lhand t) false] in
            List.fold_left
              (fun acc c -> match acc with Some _ -> acc | None -> c)
              None cands) ants in
      let range_closed =
        let refute bth k is_add uopt th swap =
          let k_tm = bridge_int_lit k and z = bridge_int_lit num_0 in
          let raw = if swap then SYM th else th in
          let eth =
            if is_add then
              (match uopt with
               | Some u ->
                   let h1 =
                     EQ_MP (SYM (ISPECL [u; z; k_tm] INT_EQ_SUB_LADD)) raw in
                   REWRITE_RULE [INT_SUB_LZERO] h1
               | None -> failwith "BRIDGE_ORACLE_TAC: add shape without atom")
            else raw in
          let negk = mk_comb (bridge_int_neg_tm, k_tm) in
          let hb = REWRITE_RULE [eth] bth in
          let hneg =
            EQT_ELIM (INT_REDUCE_CONV
              (mk_binop `(<):int->int->bool` negk z)) in
          (* `INT_LET_ANTISYM' is `~(x <= y /\ y < x)', a negated
             conjunction; `MP' needs an implication, so `NOT_ELIM' turns it
             into `(x <= y /\ y < x) ==> F' before the pair is applied. *)
          let fth =
            MP (NOT_ELIM (ISPECL [z; negk] INT_LET_ANTISYM))
               (CONJ hb hneg) in
          EQ_MP (SYM w_eq) (CONTR w' fth) in
        let rec go bs =
          match bs with
          | [] -> None
          | (x, bth) :: rest ->
              (match List.find_opt
                       (fun (x',_,_,_,_,_) -> aconv x x') range_eqs with
               | Some (_, k, is_add, uopt, th, swap) ->
                   Some (refute bth k is_add uopt th swap)
               | None -> go rest) in
        go range_bounds in
      match range_closed with
      | Some closed ->
          bridge_slice_note "ORACLE close range-refutation ants=%d"
            (List.length ants);
          ACCEPT_TAC closed (asl,w)
      | None ->
      bridge_slice_note "ORACLE close range-nomatch ants=%d" (List.length ants);
      (* XXVII.B9, Task 2a: order-antisymmetry refutation.

         A branch splitter can leave both `a <= b' and `b < a' (or both
         `a < b' and `b < a') among the antecedents.  Over the integers that
         pair is unsatisfiable, and the refutation is the two-premise Farkas
         combination with multipliers `(1,1)': `INT_LET_ANTISYM' is
         `~(x <= y /\ y < x)' and `INT_LT_ANTISYM' is `~(x < y /\ y < x)', so
         `NOT_ELIM' turns the chosen instance into an implication, `CONJ'
         pairs the two hypotheses, `MP' yields `F', and `CONTR w'' closes any
         goal.

         A branch condition may also arrive *negated*: `~(a <= b)' is `b < a'
         (`INT_NOT_LE') and `~(a < b)' is `b <= a' (`INT_NOT_LT').  Those are
         normalised first, so the `~(n <= m)' / `~(m < n)' pair of the `sub'
         branches 19/20 and 23/24 is the same contradiction.  Detection is pure
         `aconv' on the two sides and builds the (single) conversion only on a
         match, so a no-match costs no inferences.  On `sub' this handles
         twelve of the twenty-four branches; the arithmetic close there costs
         ~100,000 inferences for a fact this pair proves in under fifty. *)
      let order_closed () =
        (* the normalised comparison is built lazily, so a no-match spends no
           inference on the `INT_NOT_LE'/`INT_NOT_LT' conversion *)
        let normalise th =
          match concl th with
          | Comb(Comb(Const("int_le",_),a),b) ->
              Some (a, b, true, (fun () -> th))
          | Comb(Comb(Const("int_lt",_),a),b) ->
              Some (a, b, false, (fun () -> th))
          | Comb(Const("~",_), p) ->
              (match p with
               | Comb(Comb(Const("int_le",_),a),b) ->
                   Some (b, a, false,
                         (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LE) th))
               | Comb(Comb(Const("int_lt",_),a),b) ->
                   Some (b, a, true,
                         (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LT) th))
               | _ -> None)
          | _ -> None in
        let ords = List.filter_map normalise ants in
        let le_ants = List.filter (fun (_,_,l,_) -> l) ords
        and lt_ants = List.filter (fun (_,_,l,_) -> not l) ords in
        let close mk mg x y lemma =
          let lth = mk () and gth = mg () in
          let fth =
            MP (NOT_ELIM (ISPECL [x;y] lemma)) (CONJ lth gth) in
          EQ_MP (SYM w_eq) (CONTR w' fth) in
        let swapped_in hay (x, y) =
          List.find_opt (fun (a, b, _, _) -> aconv a y && aconv b x) hay in
        let rec le_first = function
          | [] -> None
          | (x, y, _, mk) :: rest ->
              (match swapped_in lt_ants (x, y) with
               | Some (_, _, _, mg) ->
                   Some (close mk mg x y INT_LET_ANTISYM)
               | None -> le_first rest) in
        match le_first le_ants with
        | Some closed -> Some closed
        | None ->
            let rec lt_first = function
              | [] -> None
              | (x, y, _, mk) :: rest ->
                  (match swapped_in lt_ants (x, y) with
                   | Some (_, _, _, mg) ->
                       Some (close mk mg x y INT_LT_ANTISYM)
                   | None -> lt_first rest) in
            lt_first lt_ants in
      (* XXVII.B5, Task 1: literal and polynomial-AC complements.

         The `CONJ_ACI_RULE' matcher above only sees a contradiction whose two
         sides are conjunction terms.  Two further shapes are left over from a
         branch split, and both are still purely propositional:

           (a) a *literal* complement, an antecedent `P' together with another
               `~P'.  The same `MP (NOT_ELIM nth)' chain closes it with no
               conversion at all; that is the `&0 <= &(val V)' against
               `~(&0 <= &(val V))' pair of the `neg' profile.

           (b) a *polynomial-AC* complement, `P' and `~Q' where `P' and `Q'
               differ only in the association and order of `+' and `*' inside
               their integer subterms.  The decision is `INT_POLY_CONV', the
               ring module's canonical polynomial normaliser: it is a
               *conversion*, not a search, every rewrite is a theorem, and its
               normal form is a fixed function of the polynomial (`int.ml'
               instantiates it with the total order on terms as the variable
               order).  It is applied only after the cheap structural
               prefilter below agrees, so a no-match costs no inferences.

         Both results fold into `slim_closed' below and so return through the
         slim close's `ACCEPT_TAC' line, which is the text the phase
         instrumentation brackets with `bridge:close-exit'; the bracket stays
         exactly one enter/exit pair per branch and the close cost stays its
         difference.  The `ORACLE close prop-kind=...' line names the route. *)
      let bridge_lf_sorted (xs,c) =
        let tagged = List.map (fun (t,k) -> (string_of_term t, t, k)) xs in
        let tagged = List.sort (fun (a,_,_) (b,_,_) -> compare a b) tagged in
        (List.map (fun (_,t,k) -> (t,k)) tagged, c) in
      let rec bridge_ac_norm tm =
        if type_of tm = `:int` then
          (match bridge_lf_of_term tm with
           | Some lf -> bridge_lf_term (bridge_lf_sorted lf)
           | None -> tm)
        else if is_comb tm then
          mk_comb(bridge_ac_norm (rator tm), bridge_ac_norm (rand tm))
        else if is_abs tm then
          mk_abs(fst (dest_abs tm), bridge_ac_norm (snd (dest_abs tm)))
        else tm in
      let rec bridge_ac_norm_conv tm =
        if type_of tm = `:int` then INT_POLY_CONV tm
        else if is_comb tm then
          MK_COMB(bridge_ac_norm_conv (rator tm), bridge_ac_norm_conv (rand tm))
        else if is_abs tm then
          ABS (fst (dest_abs tm)) (bridge_ac_norm_conv (snd (dest_abs tm)))
        else REFL tm in
      let rec bridge_top_head t = if is_comb t then bridge_top_head (rator t) else t in
      let prop_neg_ants =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Const("~",_), q) -> Some (th, q)
            | _ -> None) ants in
      let prop_pos_ants = List.map (fun th -> (th, concl th)) ants in
      let literal_closed () =
        let rec go = function
          | [] -> None
          | (nth, q) :: rest ->
              (match List.find_opt (fun (_, p) -> aconv p q) prop_pos_ants with
               | None -> go rest
               | Some (pth, _) ->
                   bridge_slice_note "ORACLE close prop-kind=literal ants=%d"
                     (List.length ants);
                   Some (EQ_MP (SYM w_eq) (CONTR w' (MP (NOT_ELIM nth) pth)))) in
        go prop_neg_ants in
      let ac_closed () =
        if prop_neg_ants = [] then None else
        let neg_heads = List.map (fun (_, q) -> bridge_top_head q) prop_neg_ants in
        let positives =
          List.filter_map (fun (th, p) ->
              if List.exists (aconv (bridge_top_head p)) neg_heads
              then Some (th, p, bridge_ac_norm p) else None) prop_pos_ants in
        let rec go = function
          | [] -> None
          | (nth, q) :: rest ->
              let qn = bridge_ac_norm q in
              let rec pick = function
                | [] -> go rest
                | (pth, p, pn) :: ps ->
                    if aconv pn qn && aconv (bridge_top_head p) (bridge_top_head q)
                    then
                      (try
                         let pq = CONV_RULE bridge_ac_norm_conv pth
                         and nq = NOT_ELIM (CONV_RULE bridge_ac_norm_conv nth) in
                         (match concl nq with
                          | Comb(Comb(Const("==>",_), qc), _)
                            when aconv qc (concl pq) ->
                              bridge_slice_note
                                "ORACLE close prop-kind=ac ants=%d"
                                (List.length ants);
                              Some (EQ_MP (SYM w_eq) (CONTR w' (MP nq pq)))
                          | _ -> go rest)
                       with e ->
                         bridge_slice_note "ORACLE close ac-conv failed: %s"
                           (Printexc.to_string e);
                         go rest)
                    else pick ps in
              pick positives in
        go prop_neg_ants in
      (* XXVII.B5, Task 2: the linear-identity certificate.  A branch whose
         relational facts are all satisfiable can still have a goal that is an
         exact integer combination of antecedent *equations* (the `neg'
         profile's branch 3: the chain aggregate plus the decided top carry is
         the goal, word for word, once the carry is substituted).  The weights
         are found by exact rational solving over the sparse linear forms --
         one premise, then two, then a greedy elimination -- and are then
         *verified* as integers before any proof is built.  The proof is
         `bridge_eq_scale'/`bridge_eq_add' over the flattened premises, and the
         final identity `(l - r) = (lw - rw)' is a normalisation by
         `INT_POLY_CONV', so the only arithmetic inference spent is that
         normalisation.  Nothing is asserted; a certificate that does not
         verify is a `None' and falls through to the slim and full closes.  The
         search works on string-keyed linear forms (an atom is keyed by its
         printed form, so no `aconv' walks are spent per lookup) and is forced
         only after the two propositional routes miss. *)
      let linear_certificate () =
        let int_goal =
          try is_eq w && type_of (lhand w) = `:int` with _ -> false in
        if not int_goal then None else
        let key_lf (xs,c) =
          let tagged = List.map (fun (t,k) -> (string_of_term t, k)) xs in
          (List.sort (fun (a,_) (b,_) -> compare a b) tagged, c) in
        let rec k_same xs ys =
          match xs, ys with
          | [], [] -> true
          | (a,k) :: xs', (b,j) :: ys' ->
              a = b && Num.eq_num k j && k_same xs' ys'
          | _ -> false in
        let k_equal (fs,fc) (gs,gc) = Num.eq_num fc gc && k_same fs gs in
        let rec k_merge xs ys =
          match xs, ys with
          | [], z -> z
          | z, [] -> z
          | (a,k) :: xs', (b,j) :: ys' ->
              if a = b then
                (let k' = Num.add_num k j in
                 if Num.eq_num k' num_0 then k_merge xs' ys'
                 else (a,k') :: k_merge xs' ys')
              else if compare a b < 0 then (a,k) :: k_merge xs' ys
              else (b,j) :: k_merge xs ys' in
        let k_add (fs,fc) (gs,gc) = (k_merge fs gs, Num.add_num fc gc) in
        let k_scale k (fs,fc) =
          if Num.eq_num k num_0 then ([], num_0)
          else (List.map (fun (a,j) -> (a, Num.mult_num k j)) fs,
                Num.mult_num k fc) in
        let k_at (fs,c) = function
          | None -> c
          | Some a -> (try List.assoc a fs with Not_found -> num_0) in
        let k_zero (fs,c) = fs = [] && Num.eq_num c num_0 in
        let k_int k = Num.eq_num k (Num.floor_num k) in
        let k_keys f = List.map fst (fst f) in
        let goal_key =
          match bridge_lf_of_term (lhand w), bridge_lf_of_term (rand w) with
          | Some a, Some b -> key_lf (bridge_lf_add a (bridge_lf_neg b))
          | _ -> failwith "BRIDGE_ORACLE_TAC: goal is not linear" in
        let gkeys = k_keys goal_key in
        let rows =
          List.filter_map (fun th ->
              match bridge_lf_row_of_thm th with
              | Some f -> let f' = key_lf f in
                          if k_zero f' then None else Some (th, f')
              | None -> None) ants in
        (* the position in `ants', so the certificate can name its premises *)
        let index_in_ants th =
          let rec go i = function
            | [] -> -1
            | u :: rest -> if u == th then i else go (i + 1) rest in
          go 0 ants in
        (* necessary condition for `k1 * f1 + k2 * f2 = goal' with both
           weights nonzero: an atom of one premise that the goal does not have
           must be cancelled by the other premise, and the goal's atoms must be
           covered.  A string-membership test, so the quadratic search below
           only ever runs on plausible pairs. *)
        let pair_viable f1 f2 =
          let k1s = k_keys f1 and k2s = k_keys f2 in
          List.for_all (fun a -> List.mem a gkeys || List.mem a k2s) k1s &&
          List.for_all (fun a -> List.mem a gkeys || List.mem a k1s) k2s &&
          List.for_all (fun a -> List.mem a k1s || List.mem a k2s) gkeys in
        let solve_one f h =
          match fst f with
          | [] -> None
          | (a, k0) :: _ ->
              let k = Num.div_num (k_at h (Some a)) k0 in
              if Num.eq_num k num_0 || not (k_int k) then None
              else if k_equal (k_scale k f) h then Some k else None in
        (* With the one-premise case already excluded, `k1' and `k2' are
           uniquely determined as soon as one coordinate where `(f1,f2)' is
           nonzero is combined with one where the 2x2 determinant is nonzero;
           the anchor is fixed, so this is linear in the coordinates. *)
        let solve_two f1 f2 h =
          if not (pair_viable f1 f2) then None else
          let coords =
            List.map (fun (a,_) -> Some a) (fst f1) @
            List.map (fun (a,_) -> Some a) (fst f2) @ [None] in
          let rec anchor = function
            | [] -> None
            | c :: rest ->
                let a1 = k_at f1 c and b1 = k_at f2 c in
                if Num.eq_num a1 num_0 && Num.eq_num b1 num_0 then anchor rest
                else Some (c, a1, b1) in
          match anchor coords with
          | None -> None
          | Some (c, a1, b1) ->
              let h1 = k_at h c in
              let rec try_second = function
                | [] -> None
                | d :: ds ->
                    let a2 = k_at f1 d and b2 = k_at f2 d and h2 = k_at h d in
                    let det = Num.sub_num (Num.mult_num a1 b2)
                                            (Num.mult_num a2 b1) in
                    if Num.eq_num det num_0 then try_second ds else
                    let k1 = Num.div_num
                               (Num.sub_num (Num.mult_num h1 b2)
                                            (Num.mult_num h2 b1)) det
                    and k2 = Num.div_num
                               (Num.sub_num (Num.mult_num a1 h2)
                                            (Num.mult_num a2 h1)) det in
                    if not (k_int k1) || not (k_int k2) then None
                    else if k_equal
                              (k_add (k_scale k1 f1) (k_scale k2 f2)) h
                    then Some (k1, k2) else None in
              try_second coords in
        let rec first_one = function
          | [] -> None
          | (th, f) :: rest ->
              (match solve_one f goal_key with
               | Some k -> Some [(th, k)]
               | None -> first_one rest) in
        let rec first_two = function
          | [] -> None
          | (th, f) :: rest ->
              let rec inner = function
                | [] -> first_two rest
                | (u, fu) :: us ->
                    (match solve_two f fu goal_key with
                     | Some (k1, k2) -> Some [(th, k1); (u, k2)]
                     | None -> inner us) in
              (match inner rest with
               | Some ws -> Some ws
               | None -> first_two rest) in
        let greedy () =
          let rec step acc res avail depth =
            if k_zero res then Some (List.rev acc)
            else if depth <= 0 then None
            else
              let rec exact = function
                | [] -> None
                | (th, f) :: rest ->
                    (match solve_one f res with
                     | Some k -> Some [(th, k)]
                     | None -> exact rest) in
              (match exact avail with
               | Some ws -> Some (List.rev_append acc ws)
               | None ->
                   (match fst res with
                    | [] -> None
                    | (a, ka) :: _ ->
                        let rec pick = function
                          | [] -> None
                          | (th, f) :: rest ->
                              let k0 = k_at f (Some a) in
                              if Num.eq_num k0 num_0 then pick rest else
                              let k = Num.div_num ka k0 in
                              if not (k_int k) || Num.eq_num k num_0
                              then pick rest else
                              let res' = k_add res (k_scale (Num.minus_num k) f) in
                              if List.length (fst res') < List.length (fst res)
                              then Some (th, k, res') else pick rest in
                        (match pick avail with
                         | None -> None
                         | Some (th, k, res') ->
                             step ((th, k) :: acc) res'
                               (List.filter
                                  (fun (u,_) -> not (aconv (concl u) (concl th)))
                                  avail)
                               (depth - 1)))) in
          step [] goal_key rows 6 in
        (* XXVII.B9, Task 2b: mask-substitution identity search.

           The greedy above only continues while the residual's support
           *shrinks*.  A mask equation `mask + k = val' moves support from
           `mask' to `val' without shrinking it, so a certificate of the shape
           `agg0 + agg1 + B^4 * fact + B^3 * mask_eq' (the `sub' wrap branches)
           is invisible to it: `first_one' and `first_two' cannot reach four
           premises and the greedy rejects the non-shrinking step.  This
           bounded depth-first search accepts any step that cancels the
           residual's leading atom, tries every unused premise (so it
           backtracks, unlike the greedy), and keeps each premise at most once;
           depth 6 with at most five equation premises is a few dozen nodes.
           It runs only after one/two/greedy all miss, so `add' and `neg' keep
           their routes, and the candidate is still *verified* by the
           `INT_POLY_CONV' identity below before any proof is built. *)
        let search () =
          let rec step acc res avail depth =
            if k_zero res then Some (List.rev acc)
            else if depth <= 0 then None
            else
              (match fst res with
               | [] -> None
               | (a, ka) :: _ ->
                   let rec try_rows = function
                     | [] -> None
                     | (th, f) :: rest ->
                         let k0 = k_at f (Some a) in
                         if Num.eq_num k0 num_0 then try_rows rest else
                         let k = Num.div_num ka k0 in
                         if not (k_int k) || Num.eq_num k num_0
                         then try_rows rest else
                         let res' = k_add res (k_scale (Num.minus_num k) f) in
                         let avail' =
                           List.filter
                             (fun (u,_) -> not (aconv (concl u) (concl th)))
                             avail in
                         (match step ((th, k) :: acc) res' avail' (depth - 1) with
                          | Some ws -> Some ws
                          | None -> try_rows rest) in
                   try_rows avail) in
          step [] goal_key rows 6 in
        let cert =
          match first_one rows with
          | Some ws -> Some ws
          | None ->
              (match first_two rows with
               | Some ws -> Some ws
               | None ->
                   (match greedy () with
                    | Some ws -> Some ws
                    | None -> search ())) in
        match cert with
        | None -> None
        | Some weights ->
            let weights =
              List.filter (fun (_, k) -> not (Num.eq_num k num_0)) weights in
            let scaled =
              List.map (fun (th, k) -> (k, bridge_flat_th th)) weights in
            (try
               (match scaled with
                | [] -> None
                | (w0, fth0) :: frest ->
                    let folded =
                      List.fold_left (fun acc (w, th) ->
                          bridge_eq_add acc (bridge_eq_scale th w))
                        (bridge_eq_scale fth0 w0) frest in
                    let sub = `(-):int->int->int` in
                    let l = lhand (concl folded) and r = rand (concl folded) in
                    let lw = lhand w and rw = rand w in
                    let p_fold = INT_POLY_CONV (mk_binop sub l r)
                    and p_goal = INT_POLY_CONV (mk_binop sub lw rw) in
                    if not (aconv (rand (concl p_fold)) (rand (concl p_goal)))
                    then None else
                    let same_diff = TRANS p_goal (SYM p_fold) in
                    let lr_zero =
                      TRANS (AP_THM (AP_TERM sub folded) r)
                        (ISPEC r INT_SUB_REFL) in
                    let zero_th = TRANS same_diff lr_zero in
                    let eq_rule =
                      REWRITE_RULE [INT_ADD_LID]
                        (ISPECL [lw; rw; bridge_int_lit num_0]
                           INT_EQ_SUB_RADD) in
                    bridge_slice_note
                      "ORACLE close linear-cert premises=%d weights=[%s] ants=%d"
                      (List.length weights)
                      (String.concat ","
                         (List.map (fun (th, k) ->
                              Printf.sprintf "#%d:%s" (index_in_ants th)
                                (Num.string_of_num k)) weights))
                      (List.length ants);
                    Some (EQ_MP eq_rule zero_th))
             with e ->
               bridge_slice_note "ORACLE close linear-cert failed: %s"
                 (Printexc.to_string e);
               None) in
      (* XXIII.B3 probe: the close still pays to normalise every direct bound
         (`&0 <= &(val w)', `&(bitval b) < &1', ...).  Those are the antecedents
         `bridge_close_hyps' was written to drop, but the oracle path never used
         it.  Try the set without them first; the anchor line below is the exact
         full-set close and the fallback, so a wrong guess costs one failed
         attempt and cannot change the result. *)
      let slim =
        aggregates @ facts' @
        List.filter (fun th -> not (bridge_is_direct_bound th)) side_hyps @
        extra_eqs in
      (* XXVII.B11: sparse Farkas refutation of the relational slice.  The
         support search below is pure `Num' arithmetic over the sparse linear
         forms; no kernel inference is spent on a no-match. *)
      let farkas_closed () =
        try
          let facts =
            List.filter_map (fun (th) ->
                match bridge_farkas_shape_of_thm th with
                | None -> None
                | Some shape ->
                    let pos = bridge_farkas_pos_of_shape shape in
                    (match bridge_lf_of_term pos with
                     | Some lf -> Some (th, shape, pos, lf)
                     | None -> None))
              ants in
          let nf = List.length facts in
          if nf = 0 then None else
          let arr = Array.of_list facts in
          (* cancel every residual atom with a `&(val ..) >= &0' fact; its
             coefficient must be a non-positive integer *)
          let cancel r =
            let rec go acc = function
              | [] -> Some (List.rev acc)
              | (a,k) :: rest ->
                  if (bridge_is_val_atom a || bridge_is_bitval_atom a) &&
                     Num.le_num k num_0 &&
                     Num.eq_num k (Num.floor_num k)
                  then go ((a, Num.minus_num k) :: acc) rest
                  else None in
            (match go [] (fst r) with
             | Some ms -> Some (snd r, ms)
             | None -> None) in
          let combine idxs ks =
            let r = List.fold_left2 (fun acc i k ->
                let (_,_,_,lf) = arr.(i) in
                bridge_lf_add acc (bridge_lf_scale (Num.num_of_int k) lf))
                ([], num_0) idxs ks in
            cancel r in
          let rec idx_subsets k = function
            | _ when k = 0 -> [[]]
            | [] -> []
            | i :: rest ->
                List.map (fun c -> i :: c) (idx_subsets (k-1) rest) @
                idx_subsets k rest in
          let rec bridge_iota n =
            if n <= 0 then [] else bridge_iota (n-1) @ [n-1] in
          let all_subsets =
            List.concat
              (List.map (fun k -> idx_subsets k (bridge_iota nf)) [1;2;3]) in
          let result = ref None in
          let try_support idxs ks =
            match combine idxs ks with
            | Some (c, ms) when Num.lt_num c num_0 ->
                result := Some (idxs, ks, c, ms)
            | _ -> () in
          (* pass A: supports of size <= 3 with unit multipliers *)
          List.iter (fun idxs ->
              if !result = None then
                try_support idxs (List.map (fun _ -> 1) idxs)) all_subsets;
          (* pass B: small multipliers 1..3, bounded to 300 trials *)
          (if !result = None then begin
             let budget = ref 0 in
             let rec products s =
               if s = 0 then [[]]
               else List.concat (List.map (fun k ->
                     List.map (fun c -> k :: c) (products (s-1))) [1;2;3]) in
             List.iter (fun idxs ->
                 let s = List.length idxs in
                 List.iter (fun ks ->
                     if !result = None && !budget < 300 then begin
                       incr budget; try_support idxs ks end)
                   (products s)) all_subsets
           end);
          match !result with
          | None -> None
          | Some (idxs, ks, c, ms) ->
              let stage = ref "start" in
              (try
                 let parts = ref [] in
                 List.iter2 (fun i k ->
                     stage := Printf.sprintf "pos%d" i;
                     let (th, shape, pos, _) = arr.(i) in
                     let h0 = bridge_farkas_pos_thm th shape in
                     stage := Printf.sprintf "scale%d" i;
                     parts := bridge_farkas_scale_le h0 (Num.num_of_int k) pos
                              :: !parts)
                   idxs ks;
                 List.iter (fun (a,m) ->
                     stage := "nonneg";
                     parts := bridge_nonneg_atom_thm m a :: !parts) ms;
                 (match !parts with
                  | [] -> None
                  | (h0,t0) :: rest ->
                      stage := "add";
                      let (hsum, sum) =
                        List.fold_left (fun (h,t) (h',t') ->
                            bridge_add_le h t h' t') (h0,t0) rest in
                      stage := "ring";
                      let lit = bridge_int_lit c in
                      let hid = prove(mk_eq(sum, lit), CONV_TAC INT_RING) in
                      stage := "ground";
                      let hlt =
                        prove(mk_binop bridge_int_lt_tm lit bridge_int_zero_tm,
                              INT_ARITH_TAC) in
                      stage := "rewrite";
                      let hneg = REWRITE_RULE [SYM hid] hlt in
                      stage := "close";
                      let fth =
                        MP (NOT_ELIM
                              (ISPECL [bridge_int_zero_tm; sum] INT_LET_ANTISYM))
                           (CONJ hsum hneg) in
                      bridge_slice_note
                        "ORACLE close farkas support=%d const=%s"
                        (List.length idxs) (Num.string_of_num c);
                      Some (EQ_MP (SYM w_eq) (CONTR w' fth)))
               with e ->
                 bridge_slice_note
                   "ORACLE close farkas-build failed stage=%s support=[%s]: %s"
                   !stage (String.concat "," (List.map string_of_int idxs))
                   (Printexc.to_string e);
                 None)
        with e ->
          bridge_slice_note "ORACLE close farkas-error: %s"
            (Printexc.to_string e);
          None in
      let slim_closed =
        match literal_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close literal-nomatch ants=%d"
          (List.length ants);
        match ac_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close ac-nomatch ants=%d" (List.length ants);
        match order_closed () with
        | Some closed ->
            bridge_slice_note "ORACLE close order-refutation ants=%d"
              (List.length ants);
            Some closed
        | None ->
        bridge_slice_note "ORACLE close order-nomatch ants=%d"
          (List.length ants);
        match linear_certificate () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close linear-nomatch ants=%d" (List.length ants);
        match farkas_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close farkas-nomatch ants=%d" (List.length ants);
        if List.length slim < List.length ants then
          (try
             let th = blc_prove_imps "bridge_oracle_slim" slim w' in
             bridge_slice_note "ORACLE close slim ok ants=%d (full %d)"
               (List.length slim) (List.length ants);
             Some (EQ_MP (SYM w_eq)
                     (List.fold_left (fun acc h -> MP acc h) th slim))
           with _ ->
             bridge_slice_note "ORACLE close slim failed ants=%d (full %d)"
               (List.length slim) (List.length ants);
             None)
        else None in
      match slim_closed with
      | Some closed -> ACCEPT_TAC closed (asl,w)
      | None ->
      let th = blc_prove_imps "bridge_oracle_full" ants w' in
      let closed = List.fold_left (fun acc h -> MP acc h) th ants in
      let closed = EQ_MP (SYM w_eq) closed in
      bridge_slice_note "ORACLE close ok";
      ACCEPT_TAC closed (asl,w)
    with e ->
      bridge_slice_note "ORACLE close failed: %s" (Printexc.to_string e);
      raise e;;

(* A kept branch condition is a *disjunction* (`word_ult s x \/ word_ule p s')
   after normalisation.  Handing that to `INT_ARITH' makes it case-split
   internally, which multiplies the constraint set and exhausted the stack.
   Split it explicitly instead: one branch per disjunct, each conjunctive. *)
let bridge_is_int_disj th =
  match concl th with
  | Comb(Comb(Const("\\/",_),a),b) ->
      let has_int t = List.exists (fun u -> match u with
          | Comb(Const("int_of_num",_),_) -> true | _ -> false)
          (find_terms (fun _ -> true) t) in
      has_int a && has_int b
  | _ -> false;;

let rec BRIDGE_SPLIT_INT_DISJ_TAC (asl,w) =
  match List.find_opt (fun (_,th) -> bridge_is_int_disj th) asl with
  | None -> ALL_TAC (asl,w)
  | Some (_,th) -> (DISJ_CASES_TAC th THEN BRIDGE_SPLIT_INT_DISJ_TAC) (asl,w);;

(* report the residual goal and hypotheses when a stage does not finish.  It
   prints only under `--mode phase' (csat_mark_enabled), so a normal answer is
   silent; a failure is still a failure. *)
let BRIDGE_ALGEBRA_TAC : tactic =
  let str t =
    let s = string_of_term t in
    if String.length s > 4000 then String.sub s 0 4000 ^ "..." else s in
  let at stage (t:tactic) : tactic =
    fun g ->
      try t g
      with e ->
        let (asl,w) = g in
        bridge_slice_note "ALG_FAIL stage=%s goal=%s" stage (str w);
        List.iteri (fun i (_,th) ->
          bridge_slice_note "ALG_HYP %d %s" (i + 1) (str (concl th))) asl;
        raise e in
  fun g ->
    (at "canon-zero" BRIDGE_CANON_ZERO_SELECT_TAC THEN
     at "normalise" BRIDGE_ALG_NORM_TAC THEN
     at "hoist-facts" BRIDGE_HOIST_AGG_FACTS_TAC THEN
     at "split-conditions" BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     at "renormalise" BRIDGE_ALG_NORM_TAC THEN
     at "zero-fold" BRIDGE_ZERO_FOLD_TAC THEN
     at "decide-bitvals" BRIDGE_DECIDE_BITVALS_TAC THEN
     at "bounds" BRIDGE_ATOM_BOUNDS_TAC THEN
     at "reduce" BRIDGE_INT_REDUCE_TAC THEN
     at "mask-split" BRIDGE_AND_MASK_FACTS_TAC THEN
     at "split-disj" BRIDGE_SPLIT_INT_DISJ_TAC THEN
     at "oracle" BRIDGE_ORACLE_TAC) g;;

(* the same route, with the residue closed algebraically and no SAT call.

   XXX.C: the aggregate/fact hoist runs *above* the written-value split, once per
   theorem where the branch-independent aggregate is single-carrier (`neg').  The
   hoist needs the integer chain equations, which only exist after the
   assumptions have been taken through `BRIDGE_TO_WORD_CONV' and
   `BRIDGE_ALG_NORM_ASSUM'; those two conversions are therefore run on the
   assumptions once, before the split.  They touch assumptions only -- the goal
   (and so the conditions the split reads) is unchanged -- and the later
   per-assumption conversion after `expand' is kept: the split *adds* word-level
   branch conditions that still need it.  Every hoisted fact is `ASSUME_TAC'ed,
   so it is a kernel proof inherited by all branches; a failed or gated hoist is a
   no-op and the per-branch proof stays the fallback.

   XXVIII.D / XXIX.D: `BRIDGE_CANON_ZERO_SELECT_TAC' runs *first*, before the
   assumptions are normalised and before the first conditional split, so the
   machine's `val (word_sub V (word 0)) = 0' select condition is reduced to the
   per-limb zero test while it is still a subtraction (see 6c.2c2).  It touches
   the goal and the assumptions by kernel-checked rewrites only, and the goal's
   statement is unchanged (`CONV_TAC' proves the original from the rewritten
   form).  A goal with no zero selector is left alone. *)
let BRIDGE_FINISH_KEEP_ALG_TAC expand : tactic =
  fun g ->
    bridge_attempt_tac
      (BRIDGE_CANON_ZERO_SELECT_TAC THEN
       RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
       RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
       BRIDGE_HOIST_AGG_FACTS_TAC THEN
       BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
       BRIDGE_ZERO_TEST_TAC THEN
       expand THEN
       RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
       CONV_TAC BRIDGE_TO_WORD_CONV THEN
       BRIDGE_ALGEBRA_TAC) g;;

(* ------------------------------------------------------------------------- *)
(* 7. Entry points.  `pth' is the definition theorem of the modulus, so the  *)
(* numeral replaces the constant before anything is decided.                 *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_ZERO_LT_TAC p : tactic =
  SUBGOAL_THEN (mk_comb(mk_comb(`(<):num->num->bool`, `0`), p))
   (fun th -> ASSUME_TAC th) THENL [ARITH_TAC; ALL_TAC];;

(* the modulus constant has to be replaced in the assumptions as well as in   *)
(* the goal: the range hypotheses are stated about the constant.            *)
let BRIDGE_REWRITE_MODULUS pth : tactic =
  RULE_ASSUM_TAC(REWRITE_RULE[pth]) THEN REWRITE_TAC[pth];;

(* add: the spec is `(m + n) MOD p = <written value>' *)
let BRIDGE_ADD_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  (fun (asl,w) ->
    let (lhs,_) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let cond = mk_comb(mk_comb(`(<):num->num->bool`, sum), p) in
    (BRIDGE_ZERO_LT_TAC p THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[ADD_MOD_LT] THEN BRIDGE_FINISH_TAC expand;
       SUBGOAL_THEN (mk_comb(mk_comb(`(<=):num->num->bool`, p), sum))
         ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
       ASM_SIMP_TAC[ADD_MOD_GE] THEN CONV_TAC SYM_CONV THEN
       ASM_SIMP_TAC[ADD_GE_SUM] THEN BRIDGE_FINISH_TAC expand]) (asl,w));;

(* add, through the reference function.  The split above decides `(m+n) MOD p'
   by cases on the modulus; this route carries the MOD inside ADD_REF_VAL_WORD
   instead, so the only per-curve obligation is a pure word equation

     val(ref_add (word p) x y) = val w

   with `x < p' and `y < p' among the bit-level hypotheses.  `expand' is the
   caller's bignum expansion (BIGNUM_OF_WORDLIST_CONV), applied first so the
   written value is a flat digit sum we can fold into one word. *)
let BRIDGE_ADD_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let (bx,by) = dest_binop `(+):num->num->num` sum in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS bx in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS by in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    (* the bounds are ambient hypotheses, stated about the digit sums *)
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_ADD_REF_TAC: missing `x < p' hypothesis" in
    let hltx = REWRITE_RULE[GSYM thx] (bound bx)
    and hlty = REWRITE_RULE[GSYM thy] (bound by) in
    (* ADD_REF_VAL_WORD at the operand width, with the two bounds discharged *)
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] ADD_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 4 then
      failwith "BRIDGE_ADD_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    (* the two bounds stay as hypotheses of the rewrite: they are exactly the
       ambient `val x < p' / `val y < p' assumptions, and ASM_REWRITE_TAC
       below discharges the subgoals they create *)
    let rth = MP lem (end_itlist CONJ [s1; s2; hltx; hlty]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w));;

(* the same route with the word residue closed by BRIDGE_ALGEBRA_TAC instead of
   by certified SAT (IX.70).  A separate entry point, so the SAT-free close is
   opt-in per theorem: every other task keeps the emitted tactic it had, and
   its inference count is unchanged.  The gate is in the emitter
   (`src/tools/emit.rs', `ALGEBRAIC_CLOSE_TASKS'), so the choice is visible in
   the emitted answer and recorded per theorem.

   The body is kept separate from the entry point so the folded residue close
   of section 11 can run the same close as a fallback on a goal it does not
   recognise, without repeating the ELIM/rewrite/expand prefix. *)
let bridge_add_ref_alg_close expand : tactic =
  fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let (bx,by) = dest_binop `(+):num->num->num` sum in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS bx in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS by in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_ADD_REF_ALG_TAC: missing `x < p' hypothesis" in
    let hltx = REWRITE_RULE[GSYM thx] (bound bx)
    and hlty = REWRITE_RULE[GSYM thy] (bound by) in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] ADD_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 4 then
      failwith "BRIDGE_ADD_REF_ALG_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let rth = MP lem (end_itlist CONJ [s1; s2; hltx; hlty]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_ALG_TAC expand) (asl,w);;

(* sub: the spec is `&<written value> = (&m - &n) rem &p' *)
let BRIDGE_SUB_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (diff,p) = dest_binop `(rem):int->int->int` rhs in
    let (m,n) = dest_binop `(-):int->int->int` diff in
    let cond = mk_comb(mk_comb(`(<):num->num->bool`, rand m), rand n) in
    (BRIDGE_ZERO_LT_TAC (rand p) THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
       ASM_SIMP_TAC[SUB_LT_SUM] THEN BRIDGE_FINISH_TAC expand;
       ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
       ASM_SIMP_TAC[SUB_GE_SUM] THEN BRIDGE_FINISH_TAC expand])
    (asl,w));;

(* neg: the spec is `&<written value> = &((p - n) MOD p)' *)
let BRIDGE_NEG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  CONV_TAC REAL_TO_INT_CONV THEN
  (fun (asl,w) ->
    let (_,rhs) = dest_eq w in
    let modtm = rand rhs in
    let (diff,p) = dest_binop `(MOD):num->num->num` modtm in
    let n = rand diff in
    let cond = mk_comb(mk_comb(`(=):num->num->bool`, n), `0`) in
    (BRIDGE_ZERO_LT_TAC p THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[NEG_MOD_ZERO] THEN BRIDGE_FINISH_KEEP_TAC expand;
       ASM_SIMP_TAC[NEG_MOD_NZ] THEN
       (* NEG_MOD_NZ leaves `&(p - n)' with `&' applied to a *num*
          subtraction.  That atom cannot be wordified (BITBLAST leaves it
          opaque and the equation comes back SAT, measured 24.728 s), and
          INT_OF_NUM_SUB rewrites the wrong way -- its statement is
          `&n - &m = &(n - m)'.  GSYM is the direction that exposes the
          subtraction to the conversion, with `n <= p' the ambient bound. *)
       ASM_SIMP_TAC[GSYM INT_OF_NUM_SUB] THEN
       BRIDGE_FINISH_KEEP_TAC expand])
    (asl,w));;

(* ========================================================================= *)
(* 8. Reference route for `sub` and `neg`.                                   *)
(*                                                                           *)
(* Same shape as `ref_add': the whole modular specification of the operation *)
(* is one word function, and a single generic lemma carries the MOD (or the  *)
(* int `rem'), so every per-task SAT instance is a pure word equation        *)
(*                                                                           *)
(*   val(<written words>) = val(ref_sub (word p) x y)                        *)
(*   val(<written words>) = val(ref_neg (word p) x)                          *)
(*                                                                           *)
(* with `val x < p', `val y < p' (`val x <= p' for neg) among the hypotheses *)
(* and the machine's own accumulator equations (including the flag word's    *)
(* defining equation) among the assumptions.  No flag *meaning* is derived,  *)
(* so no curve-specific comparison has to be proved in real arithmetic: the  *)
(* hardware carry and the reference's word comparison are related inside the *)
(* bit-level instance.                                                       *)
(*                                                                           *)
(* Note on HOL Light parsing: `-` binds tighter than `+', so `a + p - b' is  *)
(* `a + (p - b)'.  Every statement below is written in that form on purpose; *)
(* SUB_REARRANGE is the bridge between it and the `(a + p) - b' form the     *)
(* subtraction lemmas produce.                                               *)
(* ========================================================================= *)

(* sub: subtract, and add pw back exactly when the subtraction borrowed.    *)
let ref_sub = new_definition
 `ref_sub (pw:W word) (x:W word) (y:W word) =
    let d = word_sub x y in
    if word_ult x y then word_add d pw else d`;;

let MOD_ADD_SELF = prove
 (`!a p:num. (a + p) MOD p = a MOD p`,
  REPEAT GEN_TAC THEN MATCH_MP_TAC MOD_EQ THEN
  EXISTS_TAC `1` THEN REWRITE_TAC[MULT_CLAUSES]);;

let SUB_REARRANGE = prove
 (`!m n p:num. n <= p ==> (m + p) - n = m + (p - n)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC);;

(* without borrow the machine keeps x - y, which is already the residue *)
let REF_SUB_KEEP = prove
 (`!a b p:num. b <= a /\ a < p ==> a - b = (a + p - b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + p - b) = (a - b) + p` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[MOD_ADD_SELF] THEN
  CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC);;

(* with borrow the machine writes (x - y mod 2^k) + p, which wraps to x+p-y *)
let REF_SUB_BORROW = prove
 (`!a b p t s:num.
     a < b /\ b < p /\ p < t /\ s = a + (t - b)
     ==> (s + p) MOD t = (a + p - b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(s + p) = (a + p - b) + t` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[MOD_ADD_SELF] THEN
  SUBGOAL_THEN `(a + p - b) < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(a + p - b) < t` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_SIMP_TAC[MOD_LT]);;

(* The one lemma that carries MOD for subtraction; every width, every pw. *)
let SUB_REF_VAL = prove
 (`!(pw:W word) (x:W word) (y:W word).
       0 < val pw /\ val x < val pw /\ val y < val pw
       ==> val(ref_sub pw x y) = (val x + val pw - val y) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W) /\
    val(y:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_sub; LET_DEF; LET_END_DEF] THEN BETA_TAC THEN
  REWRITE_TAC[WORD_ULT] THEN
  ASM_CASES_TAC `val(x:W word) < val(y:W word)` THENL
   [ SUBGOAL_THEN `~(val(y:W word) <= val(x:W word))` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[VAL_WORD_ADD] THEN
     MATCH_MP_TAC REF_SUB_BORROW THEN REPEAT CONJ_TAC THENL
      [ ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[];
        ASM_SIMP_TAC[VAL_WORD_SUB_CASES] ];
     SUBGOAL_THEN `val(y:W word) <= val(x:W word)` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_SIMP_TAC[VAL_WORD_SUB_CASES] THEN
     MATCH_MP_TAC REF_SUB_KEEP THEN ASM_REWRITE_TAC[]]);;

let SUB_REF_VAL_WORD = prove
 (`!p (x:W word) (y:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x < p /\ val y < p
       ==> val(ref_sub (word p : W word) x y) = (val x + p - val y) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`; `(y:W word)`] SUB_REF_VAL))) THEN
  ASM_REWRITE_TAC[]);;

(* neg: zero if the input is zero, pw - x otherwise. *)
let ref_neg = new_definition
 `ref_neg (pw:W word) (x:W word) =
    if x = word(0:num) then word(0:num) else word_sub pw x`;;

let NEG_REF_VAL = prove
 (`!(pw:W word) (x:W word).
       0 < val pw /\ val x <= val pw
       ==> val(ref_neg pw x) = (val pw - val x) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_neg; GSYM VAL_EQ_0] THEN
  ASM_CASES_TAC `val(x:W word) = 0` THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0; SUB_0] THEN REWRITE_TAC[MOD_REFL];
     ASM_SIMP_TAC[VAL_WORD_SUB_CASES] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC]);;

let NEG_REF_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x <= p
       ==> val(ref_neg (word p : W word) x) = (p - val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`] NEG_REF_VAL))) THEN
  ASM_REWRITE_TAC[]);;

(* the int `rem' specification of sub, brought to the ref_sub residue *)
let SUB_INT_REM_MOD = prove
 (`!p m n:num. 0 < p /\ m < p /\ n < p
    ==> ((&m:int) - &n) rem &p = &((m + p - n) MOD p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `m < n` THENL
   [ ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
     ASM_SIMP_TAC[SUB_REARRANGE] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC;
     ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
     SUBGOAL_THEN `m + p - n = (m - n) + p` SUBST1_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     REWRITE_TAC[MOD_ADD_SELF] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC]);;

let BRIDGE_REF2_LEMMAS =
  [MOD_ADD_SELF; SUB_REARRANGE; REF_SUB_KEEP; REF_SUB_BORROW; SUB_REF_VAL;
   SUB_REF_VAL_WORD; NEG_REF_VAL; NEG_REF_VAL_WORD; SUB_INT_REM_MOD];;
let BRIDGE_SPEC_LEMMAS = BRIDGE_SPEC_LEMMAS @ BRIDGE_REF2_LEMMAS;;

(* A numeral can reach the goal in two shapes: the tagged form the parser and
   `mk_numeral` build, `NUMERAL(BIT1(BIT0(...)))`, and the same bit chain with
   the tag stripped.  Both print as the decimal literal, so the mismatch is
   invisible in a log and `aconv` alone misses the range hypothesis (measured:
   `neg_p25519`, hypothesis present, `aconv` false, `p` not `is_numeral`).
   Compare modulo the tag. *)
let rec BRIDGE_STRIP_NUMERAL tm =
  match tm with
  | Comb(Const("NUMERAL",_),x) -> BRIDGE_STRIP_NUMERAL x
  | _ -> tm;;

let rec BRIDGE_TERM_EQ (s:term) (t:term) =
  let s = BRIDGE_STRIP_NUMERAL s and t = BRIDGE_STRIP_NUMERAL t in
  aconv s t ||
  (try dest_numeral s = dest_numeral t with Failure _ -> false) ||
  (is_comb s && is_comb t &&
   BRIDGE_TERM_EQ (rator s) (rator t) && BRIDGE_TERM_EQ (rand s) (rand t));;

(* Find `tm < p` (or `tm <= p`) in the context.  Returns the hypothesis, the
   modulus term actually written there (a tagged numeral) and, when the goal's
   copy of the modulus is the untagged shape, the equation that puts the tagged
   one into the goal.  The word-level lemma's side conditions are arithmetic on
   the numeral, so the tagged form is the one to work with. *)
let BRIDGE_FIND_BOUND tag rel p tm asl =
  let pat = mk_comb(mk_comb(rel, tm), p) in
  let th =
    try snd(List.find (fun (_,th) -> BRIDGE_TERM_EQ (concl th) pat) asl)
    with Not_found ->
      failwith (tag^": missing hypothesis "^(string_of_term pat)) in
  let ph = rand (concl th) in
  let eqs =
    if aconv ph p then [] else [prove(mk_eq(p, ph), REWRITE_TAC[NUMERAL])] in
  (th, ph, eqs);;

let BRIDGE_BOUND_HYP tag p tm asl =
  BRIDGE_FIND_BOUND tag `(<):num->num->bool` p tm asl;;

let BRIDGE_LE_HYP tag p tm asl =
  BRIDGE_FIND_BOUND tag `(<=):num->num->bool` p tm asl;;

(* zero and width side conditions of the word-level ref lemmas *)
let BRIDGE_REF_SIDES tag p (lem:thm) : thm * thm =
  let ants = conjuncts (lhand (concl lem)) in
  if List.length ants < 2 then
    failwith (tag^": unexpected ref-lemma shape");
  let pos = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
  let width = prove(List.nth ants 1,
    CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
             RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
  (pos,width);;

(* sub: the spec is `&<written value> = (&m - &n) rem &p'.  The body is the
   same for the SAT close and the algebraic close (IX.83); only `finish' --
   `BRIDGE_FINISH_KEEP_TAC' or `BRIDGE_FINISH_KEEP_ALG_TAC' -- differs, so a
   measurement of one route cannot drift from the other's statement. *)
let bridge_sub_ref_core tag finish expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (_,rhs) = dest_eq w in
    let (diff,pt) = dest_binop `(rem):int->int->int` rhs in
    let (mt,nt) = dest_binop `(-):int->int->int` diff in
    let m = rand mt and n = rand nt and p0 = rand pt in
    let (hm,pm,eqm) = BRIDGE_BOUND_HYP tag p0 m asl
    and (hn,pn,eqn) = BRIDGE_BOUND_HYP tag p0 n asl in
    if not (aconv pm pn) then
      failwith (tag^": bounds use different moduli");
    let p = pm in
    let lem = SPECL [p; m; n] SUB_INT_REM_MOD in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 3 then
      failwith (tag^": unexpected spec-lemma shape");
    let zpos = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let sth = MP lem (end_itlist CONJ [zpos; hm; hn]) in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS m in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS n in
    let (lhs,_) = dest_eq w in
    let wv = rand lhs in
    let (_,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem2 = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] SUB_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES tag p lem2 in
    let hx = REWRITE_RULE[GSYM thx] hm and hy = REWRITE_RULE[GSYM thy] hn in
    let rth = MP lem2 (end_itlist CONJ [a0; a1; hx; hy]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (REWRITE_TAC(eqm @ eqn) THEN
     ASM_REWRITE_TAC[sth; INT_OF_NUM_EQ; rth; SYM thw; ref_sub;
                     LET_DEF; LET_END_DEF] THEN
     finish expand) (asl,w));;

let BRIDGE_SUB_REF_TAC expand pth : tactic =
  bridge_sub_ref_core "BRIDGE_SUB_REF_TAC" BRIDGE_FINISH_KEEP_TAC expand pth;;

let BRIDGE_SUB_REF_ALG_TAC expand pth : tactic =
  bridge_attempt_tac
    (bridge_sub_ref_core "BRIDGE_SUB_REF_ALG_TAC"
       BRIDGE_FINISH_KEEP_ALG_TAC expand pth);;

(* neg: the spec is `bignum_from_memory (...) s = (p - n) MOD p'.  As for
   `sub', the SAT and algebraic routes share the reduction and differ only in
   the finish. *)
let bridge_neg_ref_core tag finish expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (dif,pt) = dest_binop `(MOD):num->num->num` rhs in
    let n = rand dif and p0 = rand pt in
    let (hn,p,eqn) = BRIDGE_LE_HYP tag p0 n asl in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS n in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS lhs in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw] (INST_TYPE [wt,`:W`] NEG_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES tag p lem in
    let hx = REWRITE_RULE[GSYM thx] hn in
    let rth = MP lem (end_itlist CONJ [a0; a1; hx]) in
    let rth = SYM (REWRITE_RULE[thx] rth) in
    (REWRITE_TAC eqn THEN
     REWRITE_TAC[rth; SYM thw; ref_neg; LET_DEF; LET_END_DEF] THEN
     finish expand) (asl,w));;

let BRIDGE_NEG_REF_TAC expand pth : tactic =
  bridge_neg_ref_core "BRIDGE_NEG_REF_TAC" BRIDGE_FINISH_KEEP_TAC expand pth;;

let BRIDGE_NEG_REF_ALG_TAC expand pth : tactic =
  bridge_attempt_tac
    (bridge_neg_ref_core "BRIDGE_NEG_REF_ALG_TAC"
       BRIDGE_FINISH_KEEP_ALG_TAC expand pth);;

(* ========================================================================= *)
(* 9. Deriving the simulator's carry and flag facts.                        *)
(*                                                                           *)
(* The routines that compare-and-mask (P-384, and the same shape elsewhere)  *)
(* leave the proof with three obligations that used to be transcribed from   *)
(* the human proof: a per-limb carry telescope, the meaning of the compare   *)
(* flag, and the value of the CSETM mask.  The lemmas below are the general  *)
(* telescope; the tactics read the accumulator equations the simulator emits *)
(* and instantiate the lemmas at the limb words and carries actually present. *)
(* No curve constant occurs in any lemma: the modulus is an argument of the  *)
(* flag tactic and enters only as an *evaluated* instance.                   *)
(*                                                                           *)
(* The telescope is stated over `bignum_of_wordlist' because that is how the *)
(* simulator hands the limb sums back.  `LENGTH (CONS x xs)' is kept in the  *)
(* conclusion on purpose: the step lemma must compose with the previous      *)
(* step, whose exponent is `LENGTH' of the list it already built.            *)
(* ========================================================================= *)

let EXP64_SUC = prove
 (`!n:num. 2 EXP (64 * SUC n) = 2 EXP 64 * 2 EXP (64 * n)`,
  GEN_TAC THEN SUBGOAL_THEN `64 * SUC n = 64 * n + 64` SUBST1_TAC THENL
   [ARITH_TAC; ALL_TAC] THEN REWRITE_TAC[EXP_ADD] THEN ARITH_TAC);;

(* addition: one limb, carrying `b' in and `c' out *)
let CARRY_CHAIN_ADD_STEP = prove
 (`!(b:bool) (c:bool) (cf:bool) (x:int64) (y:int64) (s:int64)
    (xs:int64 list) (ys:int64 list) (ss:int64 list).
      val x + val y + bitval b = val s + 2 EXP 64 * bitval c /\
      bignum_of_wordlist xs + bignum_of_wordlist ys + bitval c =
        bignum_of_wordlist ss + 2 EXP (64 * LENGTH xs) * bitval cf
      ==> bignum_of_wordlist (CONS x xs) + bignum_of_wordlist (CONS y ys) +
            bitval b =
          bignum_of_wordlist (CONS s ss) +
            2 EXP (64 * LENGTH (CONS x xs)) * bitval cf`,
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP64_SUC] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC);;

let CARRY_CHAIN_ADD_BASE = prove
 (`!(c:bool) (cf:bool).
      c = cf
      ==> bignum_of_wordlist ([]:int64 list) +
            bignum_of_wordlist ([]:int64 list) + bitval c =
          bignum_of_wordlist ([]:int64 list) +
            2 EXP (64 * LENGTH ([]:int64 list)) * bitval cf`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_REWRITE_TAC[]);;

(* subtraction: one limb, borrowing `b' in and `c' out *)
let CARRY_CHAIN_SUB_STEP = prove
 (`!(b:bool) (c:bool) (cf:bool) (x:int64) (y:int64) (s:int64)
    (xs:int64 list) (ys:int64 list) (ss:int64 list).
      val x + 2 EXP 64 * bitval c = val y + bitval b + val s /\
      bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf =
        bignum_of_wordlist ys + bignum_of_wordlist ss + bitval c
      ==> bignum_of_wordlist (CONS x xs) +
            2 EXP (64 * LENGTH (CONS x xs)) * bitval cf =
          bignum_of_wordlist (CONS y ys) +
            bignum_of_wordlist (CONS s ss) + bitval b`,
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP64_SUC] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC);;

let CARRY_CHAIN_SUB_BASE = prove
 (`!(c:bool) (cf:bool).
      c = cf
      ==> bignum_of_wordlist ([]:int64 list) +
            2 EXP (64 * LENGTH ([]:int64 list)) * bitval cf =
          bignum_of_wordlist ([]:int64 list) +
            bignum_of_wordlist ([]:int64 list) + bitval c`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_REWRITE_TAC[]);;

(* the borrow produced by a subtract chain is the comparison *)
let SUB_FLAG_ARITH = prove
 (`!A B S E:num (cf:bool).
      A + E * bitval cf = B + S /\ S < E ==> (cf <=> A < B)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `cf:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC);;

let SUB_CHAIN_FLAG = prove
 (`!(xs:int64 list) (ys:int64 list) (ss:int64 list) (cf:bool).
      bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf =
        bignum_of_wordlist ys + bignum_of_wordlist ss /\
      LENGTH ss = LENGTH xs /\
      bignum_of_wordlist ss < 2 EXP (64 * LENGTH xs)
      ==> (cf <=> bignum_of_wordlist xs < bignum_of_wordlist ys)`,
  REPEAT STRIP_TAC THEN
  MATCH_MP_TAC (ISPECL [`bignum_of_wordlist (xs:int64 list)`;
                        `bignum_of_wordlist (ys:int64 list)`;
                        `bignum_of_wordlist (ss:int64 list)`;
                        `2 EXP (64 * LENGTH (xs:int64 list))`] SUB_FLAG_ARITH) THEN
  ASM_REWRITE_TAC[]);;

let BIGNUM_BOUND = prove
 (`!l:int64 list k. LENGTH l = k ==> bignum_of_wordlist l < 2 EXP (64 * k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPEC `l:int64 list` BIGNUM_OF_WORDLIST_BOUND_LENGTH) THEN
  ASM_REWRITE_TAC[]);;

(* the final borrow is a negation of the carry the simulator names *)
let FLAG_LE = prove
 (`!b:bool A B:num. (~b <=> A < B) ==> (b <=> B <= A)`,
  MESON_TAC[NOT_LT]);;

(* numeral normalisation of the simulator's real accumulator equations *)
let ADD_ACC_NUM_0 = prove
 (`!(x:int64) (y:int64) (z:int64) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real = &(val x) + &(val y)
      ==> val x + val y + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  REWRITE_TAC[REAL_ADD_LID] THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

let ADD_ACC_NUM = prove
 (`!(x:int64) (y:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(val y) + &(bitval b)
      ==> val x + val y + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

let SBC_ACC_NUM_0 = prove
 (`!(x:int64) (y:int64) (z:int64) (c:bool).
      --(&2 pow 64) * &(bitval c) + &(val z):real =
        &(val x) - &(val y)
      ==> val x + 2 EXP 64 * bitval c = val y + bitval F + val z`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  REWRITE_TAC[REAL_ADD_RID] THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

let SBC_ACC_NUM = prove
 (`!(x:int64) (y:int64) (z:int64) (b:bool) (c:bool).
      --(&2 pow 64) * &(bitval c) + &(val z):real =
        &(val x) - &(val y) - &(bitval b)
      ==> val x + 2 EXP 64 * bitval c = val y + bitval b + val z`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

let ADC_NUM = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val z + 2 EXP 64 * bitval c = val x + bitval b`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

let BRIDGE_REAL_BITVAL_NOT = prove
 (`!b:bool. &(bitval(~b)):real = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; REAL_SUB_RZERO; REAL_SUB_REFL]);;

let REAL_EXP64_SUB1 = prove
 (`&(2 EXP 64 - 1):real = &2 pow 64 - &1`,
  CONV_TAC SYM_CONV THEN
  MP_TAC (MATCH_MP REAL_OF_NUM_SUB (ARITH_RULE `1 <= 2 EXP 64`)) THEN
  REWRITE_TAC[REAL_OF_NUM_POW] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]);;

let VAL_WORD_ALLONES = prove
 (`val(word (2 EXP 64 - 1):int64) = 2 EXP 64 - 1`,
  REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  SUBGOAL_THEN `2 EXP 64 - 1 < 2 EXP 64` ASSUME_TAC THENL
   [ARITH_TAC; ASM_SIMP_TAC[MOD_LT]]);;

(* an all-ones limb written by ADCS x XZR is a subtract-with-borrow limb *)
let ADC_ALLONES_NUM = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val x + 2 EXP 64 * bitval(~c) =
          val(word (2 EXP 64 - 1):int64) + bitval(~b) + val z`,
  REPEAT GEN_TAC THEN REWRITE_TAC[VAL_WORD_ALLONES] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  REWRITE_TAC[BRIDGE_REAL_BITVAL_NOT; REAL_EXP64_SUB1] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

(* a two-bit CSETM condition and its mask word *)
let VAL_WORD_ADD_BITVAL = prove
 (`!a b:bool.
      val(word_add (word (0 + bitval a):int64) (word (bitval b):int64)) =
      bitval a + bitval b`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `bitval a + bitval b < 2 EXP 64` ASSUME_TAC THENL
   [MP_TAC (SPEC `a:bool` BITVAL_BOUND) THEN
    MP_TAC (SPEC `b:bool` BITVAL_BOUND) THEN ARITH_TAC;
    ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; DIMINDEX_64; MOD_LT;
                 ADD_CLAUSES]]);;

let BITVAL_ADD_ZERO = prove
 (`!a b:bool. bitval a + bitval b = 0 <=> ~a /\ ~b`,
  REPEAT GEN_TAC THEN ASM_CASES_TAC `a:bool` THEN
  ASM_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; ADD_CLAUSES; NOT_CLAUSES; EQ_CLAUSES] THEN
  ARITH_TAC);;

let CSETM_EQ = prove
 (`!p:bool. (if p then (word 0:int64) else word (2 EXP 64 - 1)) =
            word_neg(word (bitval(~p)))`,
  GEN_TAC THEN BOOL_CASES_TAC `p:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; word_neg] THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 64 - 1 = 18446744073709551615`] THEN
  CONV_TAC WORD_REDUCE_CONV);;

(* ========================================================================= *)
(* 9b. Parsing the accumulator state.                                        *)
(* ========================================================================= *)

let PAT_ADD0 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64))`;;
let PAT_ADD1 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64)) + &(bitval (b:bool))`;;
let PAT_SBC0 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num)`;;
let PAT_SBC1 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num) - &(bitval (b:bool))`;;
let PAT_ADC = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
               &(val (x:int64)) + &(bitval (b:bool))`;;
let PAT_NSUB = `val (x:int64) + 2 EXP 64 * bitval (c:bool) =
                val (y:int64) + bitval (b:bool) + val (z:int64)`;;

let BRIDGE_MATCH_BIND pat tm names =
  let (_,tmin,_) = term_match [] pat tm in
  map (fun v -> rev_assoc v tmin) names;;

(* the limb words the routine actually keeps in registers *)
let BRIDGE_OUTPUT_REGS asl =
  let regset = ref [] in
  List.iter (fun (_,th) ->
    match concl th with
    | Comb(Comb(Const("=",_),
                Comb(Comb(Const("read",_), Const(nm,_)), _)), rhs)
        when String.length nm > 0 && nm.[0] = 'X' ->
        if not (List.exists (aconv rhs) !regset) then regset := rhs :: !regset
    | _ -> ()) asl;
  !regset;;

(* ========================================================================= *)
(* 9c. The three tactics.                                                    *)
(* ========================================================================= *)

(* Fold the per-limb addition equations into the one telescope. *)
let BRIDGE_CARRY_CONSERVE_TAC : tactic = fun (asl,w) ->
  let recs = ref [] in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;y;b] =
        BRIDGE_MATCH_BIND PAT_ADD1 t
          [`c:bool`; `z:int64`; `x:int64`; `y:int64`; `b:bool`] in
      recs := ("A1",th,c,z,x,y,Some b) :: !recs
    with _ ->
    try
      let [c;z;x;y] =
        BRIDGE_MATCH_BIND PAT_ADD0 t
          [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
      recs := ("A0",th,c,z,x,y,None) :: !recs
    with _ -> ()) asl;
  let regset = BRIDGE_OUTPUT_REGS asl in
  let isreg z = List.exists (aconv z) regset in
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,z,_,_,_) -> isreg z) remaining in
    let cands = List.filter (fun (_,_,_,_,_,_,b) ->
        match b with Some bb -> aconv bb prev | None -> false) cands in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith "BRIDGE_CARRY_CONSERVE_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,_,b) -> b = None) !recs in
  let limbs = match start with
    | [r] -> let (_,_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) !recs) c [r]
    | _ -> failwith "BRIDGE_CARRY_CONSERVE_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_CARRY_CONSERVE_TAC: empty chain";
  let numeq (_,th,_,z,x,y,b) =
    match b with None -> MATCH_MP ADD_ACC_NUM_0 th
    | Some _ -> MATCH_MP ADD_ACC_NUM th in
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ (numeq arr.(i)) (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES; LENGTH] (fold 0) in
  ASSUME_TAC th (asl,w);;

(* Fold the compare equations and read off what the final flag means. *)
let BRIDGE_CMP_FLAG_TAC (pth:thm) : tactic = fun (asl,w) ->
  let recs = ref [] in
  let numeral_word n =
    let valth = WORD_VAL_CONV
        (mk_comb(`val:int64->num`, mk_comb(`word:num->int64`, n))) in
    (mk_comb(`word:num->int64`, n),
     AP_TERM `real_of_num:num->real` (SYM valth)) in
  let subtrahend th n =
    match n with
    | Comb(Const("val",_),w) -> (w,th)
    | _ when is_numeral n ->
        let (y,rw) = numeral_word n in (y, REWRITE_RULE[rw] th)
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: unexpected subtrahend" in
  List.iter (fun (_,th) ->
    let t = concl th in
    let addrec kind th c z x y b =
      recs := (kind,th,c,z,x,y,b) :: !recs in
    try
      let [c;z;x;n;b] =
        BRIDGE_MATCH_BIND PAT_SBC1 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`; `b:bool`] in
      let (y,th') = subtrahend th n in
      addrec "S" th' c z x y (Some b)
    with _ ->
    try
      let [c;z;x;n] =
        BRIDGE_MATCH_BIND PAT_SBC0 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`] in
      let (y,th') = subtrahend th n in
      addrec "S" th' c z x y None
    with _ ->
    try
      let [c;z;x;b] =
        BRIDGE_MATCH_BIND PAT_ADC t
          [`c:bool`; `z:int64`; `x:int64`; `b:bool`] in
      addrec "C" th c z x `word 0` (Some b)
    with _ -> ()) asl;
  let nrecs = List.map (fun (kind,th,c,z,x,y,b) ->
      match kind with
      | "S" -> (match b with
                | None -> MATCH_MP SBC_ACC_NUM_0 th
                | Some _ -> MATCH_MP SBC_ACC_NUM th)
      | _ -> REWRITE_RULE[NOT_CLAUSES] (MATCH_MP ADC_ALLONES_NUM th)) !recs in
  let nrecs = List.map (fun th ->
      let [x;c;y;b;z] =
        BRIDGE_MATCH_BIND PAT_NSUB (concl th)
          [`x:int64`; `c:bool`; `y:int64`; `b:bool`; `z:int64`] in
      (th,c,z,x,y,b)) nrecs in
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,_,_,b) -> aconv b prev) remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,b) -> aconv b `F`) nrecs in
  let limbs = match start with
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) nrecs) c [r]
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_CMP_FLAG_TAC: empty chain";
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_SUB_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else MATCH_MP CARRY_CHAIN_SUB_STEP
           (CONJ (let (th,_,_,_,_,_) = arr.(i) in th) (fold (i+1))) in
  let cons = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let tys = `:int64` in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, tys) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, tys) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, tys) in
  let cf = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let pconst = lhand (concl pth) in
  let big_conv = BIGNUM_OF_WORDLIST_CONV THENC
                 DEPTH_CONV WORD_VAL_CONV THENC
                 REWRITE_CONV[VAL_WORD_ALLONES] THENC
                 NUM_REDUCE_CONV in
  let pval = prove(mk_eq(mk_comb(`bignum_of_wordlist`,ys), pconst),
    REWRITE_TAC[pth] THEN CONV_TAC (LAND_CONV big_conv) THEN
    CONV_TAC NUM_EQ_CONV) in
  let lenf = prove(
    subst [ss, `ll:int64 list`; xs, `mm:int64 list`]
      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
    REWRITE_TAC[LENGTH]) in
  let ktm = subst [xs, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let boundf = MP (ISPECL [ss; ktm] BIGNUM_BOUND) lenf in
  let lem = ISPECL [xs; ys; ss; cf] SUB_CHAIN_FLAG in
  let th = MP lem (end_itlist CONJ [cons; lenf; boundf]) in
  let th = REWRITE_RULE[pval] th in
  let th = MATCH_MP FLAG_LE th in
  ASSUME_TAC th (asl,w);;

(* ========================================================================= *)
(* 9d. Two-sided borrow certificate for the early subtract chain.            *)
(*                                                                           *)
(* The first chain's limbs are subtract-with-borrow equations               *)
(*                                                                           *)
(*   --(&2 pow 64) * &(bitval c) + &(val z) = &(val x) - &(n) [- &(bitval b)] *)
(*                                                                           *)
(* Converting each to the natural-number form with `SBC_ACC_NUM[_0]' and     *)
(* folding with `CARRY_CHAIN_SUB_STEP' gives the single aggregate           *)
(*                                                                           *)
(*   M + R * bitval cf = N + S,   R = 2 EXP (64 * LENGTH xs),                *)
(*                                                                           *)
(* where `M = bignum_of_wordlist xs', `N = bignum_of_wordlist ys',           *)
(* `S = bignum_of_wordlist ss'.  `BIGNUM_BOUND' supplies `S < R', and        *)
(* `SUB_FLAG_ARITH' decides both sides at once:                              *)
(*                                                                           *)
(*   cf = 0  ==>  M = N + S,  S >= 0  ==>  N <= M,  so ~(M < N);             *)
(*   cf = 1  ==>  M + R = N + S,  S < R  ==>  M < N.                         *)
(*                                                                           *)
(* No `DECARRY_RULE' rewrite and no `BOUNDER_TAC' search: the only bound is  *)
(* `S < R', which `BIGNUM_BOUND' states from the limb count alone.  Nothing  *)
(* here names a width, a curve constant or an index; the chain, the words,   *)
(* the weight, the bound and the two digit-sum variables are all read from   *)
(* the accumulator equations and the context.  Any shape that does not yield *)
(* those values raises `Failure', so the caller can keep the old route.      *)
(* ========================================================================= *)

(* Every word of a flat digit sum `c0 * val w0 + c1 * val w1 + ...', in order. *)
(* The coefficients are not inspected: the word sequence is what identifies   *)
(* the digit-sum hypothesis, and a wrong match simply fails the final check. *)
let bridge_borrow_flat_words tm =
  let rec strip t =
    if is_binop `(+):num->num->num` t then
      let (a,b) = dest_binop `(+):num->num->num` t in strip a @ strip b
    else [t] in
  let word_of t =
    let fail () = failwith "BRIDGE_BORROW_FLAG_TAC: not a digit term" in
    match t with
    | Comb(Const("val",_), w) -> w
    | Comb(Comb(Const("*",_),_), v) ->
        (match v with Comb(Const("val",_), w) -> w | _ -> fail ())
    | Comb(Comb(Const("*",_),v), _) ->
        (match v with Comb(Const("val",_), w) -> w | _ -> fail ())
    | _ -> fail () in
  map word_of (strip tm);;

let rec bridge_borrow_same_words xs ys =
  match xs, ys with
  | [], [] -> true
  | x::xs, y::ys -> aconv x y && bridge_borrow_same_words xs ys
  | _ -> false;;

(* Find the context equation that turns `bignum_of_wordlist ws' into the      *)
(* variable the goal names.  The digit-sum hypothesis introduced by          *)
(* `BIGNUM_DIGITIZE_TAC' is `v = flat'; it is selected by matching the flat   *)
(* sum's `val' words against the words the accumulator equations produced,    *)
(* so no variable name or limb index is fixed here.                          *)
let bridge_borrow_connect asl bt ws =
  let matches side =
    try bridge_borrow_same_words ws (bridge_borrow_flat_words side)
    with Failure _ -> false in
  let identity side =
    prove(mk_eq(bt, side),
          CONV_TAC (LAND_CONV BIGNUM_OF_WORDLIST_CONV) THEN ARITH_TAC) in
  let rec go l =
    match l with
    | [] -> None
    | (_,h)::r ->
        (match concl h with
         | Comb(Comb(Const("=",_),a),b)
             when type_of a = `:num` && type_of b = `:num` ->
             if matches a then Some(b, TRANS (identity a) h)
             else if matches b then Some(a, TRANS (identity b) (SYM h))
             else go r
         | _ -> go r) in
  match go asl with
  | Some p -> p
  | None -> failwith "BRIDGE_BORROW_FLAG_TAC: no digit-sum equation";;

let BRIDGE_BORROW_FLAG_TAC : tactic =
  let core (asl,w) =
  let (gcf, glt) = dest_eq w in
  let (gm, gn) = dest_binop `(<):num->num->bool` glt in
  (* 1. collect the subtract-with-borrow limbs, in context order *)
  let recs = ref [] in
  let subtrahend th n =
    match n with
    | Comb(Const("val",_),wd) -> (wd,th)
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: unexpected subtrahend" in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;n;b] =
        BRIDGE_MATCH_BIND PAT_SBC1 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`; `b:bool`] in
      let (y,th') = subtrahend th n in
      recs := (th',c,z,x,y,Some b) :: !recs
    with _ ->
    try
      let [c;z;x;n] =
        BRIDGE_MATCH_BIND PAT_SBC0 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`] in
      let (y,th') = subtrahend th n in
      recs := (th',c,z,x,y,None) :: !recs
    with _ -> ()) asl;
  (* 2. each limb as a natural-number equation, then order by borrow-in *)
  let nrecs = List.map (fun (th,c,z,x,y,b) ->
      match b with
      | None -> MATCH_MP SBC_ACC_NUM_0 th
      | Some _ -> MATCH_MP SBC_ACC_NUM th) !recs in
  let nrecs = List.map (fun th ->
      let [x;c;y;b;z] =
        BRIDGE_MATCH_BIND PAT_NSUB (concl th)
          [`x:int64`; `c:bool`; `y:int64`; `b:bool`; `z:int64`] in
      (th,c,z,x,y,b)) nrecs in
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,_,_,b) -> aconv b prev) remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,b) -> aconv b `F`) nrecs in
  let limbs = match start with
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) nrecs) c [r]
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_BORROW_FLAG_TAC: empty chain";
  (* 3. fold the telescope *)
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_SUB_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else MATCH_MP CARRY_CHAIN_SUB_STEP
           (CONJ (let (th,_,_,_,_,_) = arr.(i) in th) (fold (i+1))) in
  let cons = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let tys = `:int64` in
  let xwords = List.map (fun (_,_,_,x,_,_) -> x) limbs in
  let ywords = List.map (fun (_,_,_,_,y,_) -> y) limbs in
  let swords = List.map (fun (_,_,z,_,_,_) -> z) limbs in
  let xs = mk_list (xwords, tys) in
  let ys = mk_list (ywords, tys) in
  let ss = mk_list (swords, tys) in
  let cf = let (_,c,_,_,_,_) = arr.(k-1) in c in
  if not (aconv cf gcf) then
    failwith "BRIDGE_BORROW_FLAG_TAC: top carry is not the goal flag";
  (* 4. the one required bound: S < R, from the discovered limb count *)
  let lenf = prove(
    subst [ss, `ll:int64 list`; xs, `mm:int64 list`]
      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
    REWRITE_TAC[LENGTH]) in
  let ktm = subst [xs, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let boundf = MP (ISPECL [ss; ktm] BIGNUM_BOUND) lenf in
  (* 5. cf <=> bignum xs < bignum ys *)
  let lem = ISPECL [xs; ys; ss; cf] SUB_CHAIN_FLAG in
  let th = MP lem (end_itlist CONJ [cons; lenf; boundf]) in
  (* 6. reconcile `bignum_of_wordlist xs' and `bignum_of_wordlist ys' with  *)
  (*    the two digit-sum variables of the goal, by word list, not by name  *)
  let (mt, nt) = dest_binop `(<):num->num->bool` (rand (concl th)) in
  let (vx,hx) = bridge_borrow_connect asl mt xwords in
  let (vy,hy) = bridge_borrow_connect asl nt ywords in
  let th = REWRITE_RULE[hx; hy] th in
  if not (aconv vx gm && aconv vy gn) then
    failwith "BRIDGE_BORROW_FLAG_TAC: certificate is not the goal comparison";
  if not (aconv (concl th) w) then
    failwith "BRIDGE_BORROW_FLAG_TAC: certificate does not match the goal";
  bridge_slice_note "BORROW certificate fired=1 limbs=%d" k;
  bridge_slice_note "LEVER borrow chain=%d limbs=%d result=checked" k k;
  ACCEPT_TAC th (asl,w) in
  fun (asl,w) ->
    try core (asl,w)
    with Failure msg ->
      bridge_slice_note "LEVER borrow result=skipped reason=%s"
        (String.concat "_" (String.split_on_char ' ' msg));
      failwith msg;;

(* Read the CSETM result back as a mask over the two bits it tested. *)
let PAT_MASKCOND =
 `val (word_add (word (0 + bitval (a:bool)):int64) (word (bitval (b:bool)):int64)) = 0`;;

let BRIDGE_MASK_SELECT_TAC : tactic = fun (asl,w) ->
  let pick = ref None in
  List.iter (fun (_,th) ->
    if !pick = None then
      match concl th with
      | Comb(Comb(Const("=",_), Comb(Comb(Const("read",_), _), _)), rhs) ->
          (try
             let (cnd,_) = dest_cond rhs in
             if can (BRIDGE_MATCH_BIND PAT_MASKCOND cnd)
                    [`a:bool`; `b:bool`]
             then pick := Some (th, cnd)
           with _ -> ())
      | _ -> ()) asl;
  match !pick with
  | None -> failwith "BRIDGE_MASK_SELECT_TAC: no two-bit CSETM assumption"
  | Some (th0, cnd) ->
      let [a;b] = BRIDGE_MATCH_BIND PAT_MASKCOND cnd [`a:bool`; `b:bool`] in
      let cond_eq = prove(mk_eq(cnd, mk_neg(mk_disj(a,b))),
        REWRITE_TAC[VAL_WORD_ADD_BITVAL; BITVAL_ADD_ZERO] THEN MESON_TAC[]) in
      let cth = REWRITE_RULE[NOT_CLAUSES]
                  (ISPEC (mk_neg(mk_disj(a,b))) CSETM_EQ) in
      let th = REWRITE_RULE[cond_eq] th0 in
      ASSUME_TAC (TRANS th cth) (asl,w);;

(* `BRIDGE_FINISH_KEEP_TAC` with the zero-test fold applied first, so that the
   branch condition the reference's `if x = word 0` leaves behind is the same
   limb-wise conjunction the machine's OR zero test has been folded to.
   `BRIDGE_ZERO_TEST_TAC' is section 6c.2c. *)
let BRIDGE_FINISH_KEEP_ZERO_TAC expand : tactic =
  fun g ->
    (BRIDGE_ZERO_TEST_TAC THEN
     BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV THEN
     BRIDGE_CSAT_TAC) g;;

(* neg through the reference function, with the zero test folded.  Same body as
   BRIDGE_NEG_REF_TAC; only the finish differs. *)
let BRIDGE_NEG_REF_ZERO_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (dif,pt) = dest_binop `(MOD):num->num->num` rhs in
    let n = rand dif and p0 = rand pt in
    let (hn,p,eqn) = BRIDGE_LE_HYP "BRIDGE_NEG_REF_ZERO_TAC" p0 n asl in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS n in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS lhs in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw] (INST_TYPE [wt,`:W`] NEG_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES "BRIDGE_NEG_REF_ZERO_TAC" p lem in
    let hx = REWRITE_RULE[GSYM thx] hn in
    let rth = MP lem (end_itlist CONJ [a0; a1; hx]) in
    let rth = SYM (REWRITE_RULE[thx] rth) in
    (REWRITE_TAC eqn THEN
     REWRITE_TAC[rth; SYM thw; ref_neg; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_ZERO_TAC expand) (asl,w));;

(* ========================================================================= *)
(* 10. Direct residue close for a subtract-with-borrow shape (XXXVII).       *)
(*                                                                           *)
(* The reference/aggregate/24-leaf path is not needed once the borrow is      *)
(* known.  For `arm.bignum_sub_p25519' the machine leaves                      *)
(*                                                                           *)
(*   &(val sum_s11 + 2 EXP 64 * val sum_s12 + 2 EXP 128 * val sum_s13 +       *)
(*     2 EXP 192 * val (word_and sum_s14 (word (2 EXP 63 - 1))))              *)
(*     = (&m - &n) rem &p_25519                                              *)
(*                                                                           *)
(* with the early-borrow fact `carry_s8 <=> m < n' already substituted.  The  *)
(* written value is congruent to `m - n + p * b' modulo `2 EXP 255' (the top  *)
(* limb keeps 63 bits above the three full limbs), the machine's conditional  *)
(* correction `C' satisfies `C = 2 EXP 255 - p', and the residue             *)
(*                                                                           *)
(*   r = if b then &m - &n + &p else &m - &n                                 *)
(*                                                                           *)
(* has `0 <= r < p < 2 EXP 255'.  EQUAL_FROM_CONGRUENT_REAL then turns the   *)
(* congruence into equality, and INT_REM_UNIQ turns `r' into the `rem'.       *)
(*                                                                           *)
(* Every quantity is read from the goal, the modulus definition theorem and  *)
(* the accumulator equations.  In particular the limb base is the exponent  *)
(* of the second digit, the congruence modulus is the top weight plus the    *)
(* mask width, the correction is the word under the substituted borrow       *)
(* condition, and the modulus value comes from `pth'.  Nothing here names a  *)
(* curve constant.  Any shape that does not yield those values falls through  *)
(* to the unchanged reference close.                                         *)
(* ========================================================================= *)

let bridge_sub_num_add_tm = `(+):num->num->num`
and bridge_sub_num_mul_tm = `(*):num->num->num`
and bridge_sub_num_exp_tm = `(EXP):num->num->num`
and bridge_sub_num_sub_tm = `(-):num->num->num`
and bridge_sub_num_lt_tm = `(<):num->num->bool`
and bridge_sub_int_sub_tm = `(-):int->int->int`
and bridge_sub_int_rem_tm = `(rem):int->int->int`;;

(* `2^k' as a Num value, for the small exponents a residue close needs. *)
let bridge_sub_pow2 k =
  let rec go n = if n <= 0 then num_1
    else Num.mult_num (Num.num_of_int 2) (go (n - 1)) in
  go k;;

(* Flatten the right/left-associated digit sum into its terms in order. *)
let rec bridge_sub_sum_terms tm =
  if is_binop bridge_sub_num_add_tm tm then
    let (a,b) = dest_binop bridge_sub_num_add_tm tm in
    bridge_sub_sum_terms a @ bridge_sub_sum_terms b
  else [tm];;

let bridge_sub_word_numeral tm =
  match tm with
  | Comb(Const("word",_), n) when is_numeral n -> Some(dest_numeral n)
  | _ -> None;;

(* One digit: `2 EXP e * val x', where the top digit may be `word_and' masked.
   Returns the weight exponent, the word and the (mask value, mask term). *)
let bridge_sub_digit_part tm =
  let (e, v) =
    if is_binop bridge_sub_num_mul_tm tm then
      let (w, v) = dest_binop bridge_sub_num_mul_tm tm in
      let (b, e) = dest_binop bridge_sub_num_exp_tm w in
      if not (aconv b (mk_small_numeral 2)) then
        failwith "BRIDGE_SUB_RESIDUE: digit weight is not a power of two";
      (dest_numeral e, v)
    else (num_0, tm) in
  match v with
  | Comb(Const("val",_), x) ->
      let mask =
        match x with
        | Comb(Comb(Const("word_and",_), _), Comb(Const("word",_), n))
          when is_numeral n ->
            Some(dest_numeral n, n)
        | _ -> None in
      (e, x, mask)
  | _ -> failwith "BRIDGE_SUB_RESIDUE: digit is not a `val'";;

(* The early-borrow fact leaves `bitval c' with `c' not a boolean variable. *)
let bridge_sub_borrow_condition (asl) =
  let rec scan tm =
    match tm with
    | Comb(Const("bitval",_), c) when not (is_var c) -> Some c
    | Comb(a,b) ->
        (match scan a with Some c -> Some c | None -> scan b)
    | Abs(_,b) -> scan b
    | _ -> None in
  let rec go l =
    match l with
    | [] -> None
    | (_,th)::r ->
        (match scan (concl th) with Some c -> Some c | None -> go r) in
  go asl;;

(* The conditional word the machine applies: `if cond then word C else word 0'
   in either orientation.  Its value is compared with `2^k - p' by the caller;
   the kernel proof below derives the congruence itself. *)
let bridge_sub_correction (asl) cond =
  let rec scan tm =
    let direct =
      if is_cond tm then
        let (c,(a,b)) = dest_cond tm in
        if aconv c cond then
          match bridge_sub_word_numeral a, bridge_sub_word_numeral b with
          | Some ca, Some cb ->
              if Num.eq_num cb num_0 then Some ca
              else if Num.eq_num ca num_0 then Some cb
              else None
          | _ -> None
        else None
      else None in
    match direct with
    | Some c -> Some c
    | None ->
        (match tm with
         | Comb(a,b) -> (match scan a with Some c -> Some c | None -> scan b)
         | Abs(_,b) -> scan b
         | _ -> None) in
  let rec go l =
    match l with
    | [] -> None
    | (_,th)::r ->
        (match scan (concl th) with Some c -> Some c | None -> go r) in
  go asl;;

(* A boolean abbreviation name that occurs nowhere in the goal or context. *)
let bridge_sub_fresh_bool (asl) w =
  let rec pick i =
    let name = if i = 0 then "bb" else "bb_" ^ string_of_int i in
    let v = mk_var(name,`:bool`) in
    if vfree_in v w || List.exists (fun (_,th) -> vfree_in v (concl th)) asl
    then pick (i + 1) else v in
  pick 0;;

(* Build the close for the recognised goal, or return None.  Recognition is
   purely structural and reads no curve name; the arithmetic is Harrison's
   direct-residue argument with the discovered constants. *)
let bridge_sub_residue_plan (asl) w (pth:thm) : tactic option =
  try
    let (lhs, rhs) = dest_eq w in
    let (diff, pt) = dest_binop bridge_sub_int_rem_tm rhs in
    let (mt, nt) = dest_binop bridge_sub_int_sub_tm diff in
    let m = rand mt and n = rand nt and p0 = rand pt in
    let (ihd, numsum) = dest_comb lhs in
    if not (aconv ihd bridge_int_of_num_tm) then
      failwith "BRIDGE_SUB_RESIDUE: written value is not an integer";
    let parsed = List.map bridge_sub_digit_part (bridge_sub_sum_terms numsum) in
    let limbs = List.length parsed in
    if limbs < 2 then
      failwith "BRIDGE_SUB_RESIDUE: written value is not multi-limb";
    (* limb base: the exponent step between digit 0 and digit 1 *)
    let base = match List.nth parsed 1 with (e,_,_) -> e in
    let weights_ok =
      List.for_all
        (fun (i,(e,_,_)) ->
           Num.eq_num e (Num.mult_num base (Num.num_of_int i)))
        (List.mapi (fun i p -> (i,p)) parsed) in
    if not weights_ok then
      failwith "BRIDGE_SUB_RESIDUE: digit weights are not limb-base powers";
    (* only the top digit may be masked, and the mask must be a top truncation *)
    let lower_masked =
      List.exists
        (fun (i,(_,_,m)) -> i < limbs - 1 &&
           (match m with Some _ -> true | None -> false))
        (List.mapi (fun i p -> (i,p)) parsed) in
    if lower_masked then
      failwith "BRIDGE_SUB_RESIDUE: a non-top digit is masked";
    let (top_e, top_x, top_mask) = List.nth parsed (limbs - 1) in
    let (mask_num, mask_term) =
      match top_mask with
      | Some p -> p
      | None -> failwith "BRIDGE_SUB_RESIDUE: top digit is not masked" in
    let wbits = bridge_word_width (type_of top_x) - 1 in
    if not (Num.eq_num mask_num (Num.sub_num (bridge_sub_pow2 wbits) num_1)) then
      failwith "BRIDGE_SUB_RESIDUE: mask is not a top-bit truncation";
    (* congruence modulus: top weight plus the bit kept in the top limb *)
    let k_num = Num.add_num top_e (Num.num_of_int wbits) in
    let k = Num.int_of_num k_num in
    (* the modulus value comes from its definition theorem *)
    let (pl, pr) = dest_eq (concl pth) in
    if not (aconv pl p0) then
      failwith "BRIDGE_SUB_RESIDUE: modulus theorem is not the goal modulus";
    let p_num = dest_numeral pr in
    let h_num = bridge_sub_pow2 k in
    if not (Num.lt_num num_0 p_num) || not (Num.lt_num p_num h_num) then
      failwith "BRIDGE_SUB_RESIDUE: modulus is not in (0, 2^k)";
    let delta = Num.sub_num h_num p_num in
    (* the borrow condition and the conditional correction *)
    let cond =
      match bridge_sub_borrow_condition asl with
      | Some c -> c
      | None -> failwith "BRIDGE_SUB_RESIDUE: no substituted borrow fact" in
    let expect = mk_binop bridge_sub_num_lt_tm m n in
    if not (aconv cond expect) then
      failwith "BRIDGE_SUB_RESIDUE: borrow condition is not `m < n'";
    let corr =
      match bridge_sub_correction asl cond with
      | Some c -> c
      | None -> failwith "BRIDGE_SUB_RESIDUE: no conditional correction word" in
    if not (Num.eq_num corr delta) then
      failwith "BRIDGE_SUB_RESIDUE: correction is not 2^k - p";
    (* the range hypotheses the final arithmetic consumes *)
    let (hm,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 m asl in
    let (hn,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 n asl in
    let (mname,_) = dest_var m and (nname,_) = dest_var n in
    (* the residue `r = if b then &m - &n + &p else &m - &n' *)
    let im = mk_comb(bridge_int_of_num_tm, m)
    and inn = mk_comb(bridge_int_of_num_tm, n) in
    let d = mk_binop bridge_sub_int_sub_tm im inn in
    let mid = mk_cond(cond, mk_binop bridge_int_add_tm d pt, d) in
    let dterm =
      mk_cond(cond, bridge_int_lit (Num.minus_num num_1), bridge_int_lit num_0) in
    let kterm = mk_numeral k_num in
    (* `word (2 EXP w - 1)' spelling of the top mask, proved from the goal's
       own numeral so the rewrite cannot depend on its tag *)
    let mask_redex =
      mk_binop bridge_sub_num_sub_tm
        (mk_binop bridge_sub_num_exp_tm (mk_small_numeral 2)
           (mk_small_numeral wbits))
        (mk_small_numeral 1) in
    let maskth =
      try EQT_ELIM (NUM_REDUCE_CONV (mk_eq(mask_redex, mask_term)))
      with _ -> failwith "mask-equality" in
    let bb = bridge_sub_fresh_bool asl w in
    let bbref = try mk_eq(bb, cond) with _ -> failwith "bb-equality" in
    let note () =
      bridge_slice_note
        "TEKMERION_RESIDUE_CLOSE fired=1 limbs=%d k=%d mask_bits=%d delta=%s"
        limbs k wbits (Num.string_of_num delta);
      bridge_slice_note
        "LEVER modular-projection limbs=%d k=%d mask_bits=%d result=checked"
        limbs k wbits;
      bridge_slice_note
        "LEVER aggregate-cache result=replaced-by-residue reason=modular-projection";
      bridge_slice_note
        "LEVER carry-certificate result=replaced-by-residue reason=modular-projection";
      bridge_slice_note
        "LEVER hoist result=replaced-by-residue reason=modular-projection" in
    Some(fun g ->
      let res =
        (TRANS_TAC EQ_TRANS mid THEN
         CONJ_TAC THENL
          [ ONCE_REWRITE_TAC[int_eq] THEN ONCE_REWRITE_TAC[COND_RAND] THEN
            REWRITE_TAC[int_of_num_th; int_sub_th; int_add_th];
            CONV_TAC SYM_CONV THEN MATCH_MP_TAC INT_REM_UNIQ THEN
            EXISTS_TAC dterm THEN
            MAP_EVERY UNDISCH_TAC [concl hm; concl hn] THEN
            REWRITE_TAC[GSYM INT_OF_NUM_CLAUSES; pth] THEN INT_ARITH_TAC ] THEN
         MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
         MAP_EVERY EXISTS_TAC [kterm; `&0:real`] THEN
         CONJ_TAC THENL [ BOUNDER_TAC[]; ALL_TAC ] THEN
         CONJ_TAC THENL
          [ MAP_EVERY UNDISCH_TAC [concl hm; concl hn] THEN
            REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; pth] THEN
            CONV_TAC NUM_REDUCE_CONV THEN REAL_ARITH_TAC;
            REWRITE_TAC[INTEGER_CLOSED] ] THEN
         ABBREV_TAC bbref THEN
         MAP_EVERY EXPAND_TAC [mname; nname] THEN
         REWRITE_TAC[GSYM maskth; pth] THEN
         REWRITE_TAC[VAL_WORD_AND_MASK_WORD] THEN
         CONV_TAC NUM_REDUCE_CONV THEN
         REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; REAL_OF_NUM_MOD] THEN
         ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
         COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
         CONV_TAC(DEPTH_CONV WORD_NUM_RED_CONV) THEN
         DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
         REAL_INTEGER_TAC) g in
      note ();
      res)
  with Failure msg ->
    bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s" msg;
    bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
      (String.concat "_" (String.split_on_char ' ' msg));
    None;;

(* The entry point.  The residue close fires only on the shape it can justify;
   every other goal takes the unchanged reference close.  `expanded' is the
   caller's bignum expansion, used only by the fallback (the residue goal has
   already been expanded by the emitted finalisation step). *)
let BRIDGE_SUB_RESIDUE_ALG_TAC expand pth : tactic =
  bridge_attempt_tac (fun (asl,w) ->
    let fallback () =
      bridge_sub_ref_core "BRIDGE_SUB_RESIDUE_ALG_TAC"
        BRIDGE_FINISH_KEEP_ALG_TAC expand pth (asl,w) in
    match bridge_sub_residue_plan asl w pth with
    | Some tac ->
        (fun g ->
           let note_fail () =
             bridge_slice_note
               "TEKMERION_RESIDUE_CLOSE fallback=1 reason=proof-failed";
             bridge_slice_note
               "LEVER modular-projection result=skipped reason=proof-failed" in
           try tac g with Failure _ -> (note_fail (); fallback ())) (asl,w)
    | None -> fallback ());;
(* ========================================================================= *)
(* 11. Folded additive residue close (LV).                                   *)
(*                                                                           *)
(* Unlike `sub` (section 10), the written value of an add is not a single    *)
(* flat digit sum: the machine folds the sum limb by limb and then folds a   *)
(* constant correction vector, and the written value is a selector over the  *)
(* two routes.  This close reconstructs both telescopes from the accumulator *)
(* equations in the context, reads the limb base out of each telescope's own *)
(* exponent, and applies one generic lemma:                                *)
(*                                                                           *)
(*   M < p, N < p, 2*p <= E,                                                *)
(*   M + N = S + E*bitval c8,  S + K = Z + E*bitval c13,                    *)
(*   S < E, Z < E, p + K = E                                                *)
(*     ==> (M + N) MOD p = (if c13 then Z else S).                          *)
(*                                                                           *)
(* No radix is spelled here.  `E` is the limb base of the discovered chain:  *)
(* it is the exponent `2 EXP (64 * LENGTH xs)` of the fold itself, evaluated *)
(* only after the chain has been found; the correction telescope is required *)
(* to have the same base, which is a check, not an assumption.  `S < E` and *)
(* `Z < E` are `BIGNUM_BOUND` at the discovered limb count; no limb bound is *)
(* collected by hand.                                                        *)
(*                                                                           *)
(* Recorded limitation: one base is shared by both telescopes, so a machine  *)
(* whose correction chain is wider than its sum chain is rejected here (the  *)
(* base-equality proof fails) and takes the fallback.  The shape is          *)
(* recognised structurally; an unrecognised shape raises `Failure' and the   *)
(* caller keeps its previous route.  Nothing is guessed.                     *)
(* ========================================================================= *)

let VAL_WORD_EQ_64 = prove
 (`!k:num. k < 2 EXP 64 ==> val(word k:int64) = k`,
  GEN_TAC THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  DISCH_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]);;

(* a constant limb of the correction chain as a natural-number equation *)
let ADD_ACC_NUM_CONST_W = prove
 (`!(x:int64) (z:int64) (k:num) (b:bool) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k + &(bitval b)
      ==> val x + val(word k:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  ASM_REAL_ARITH_TAC);;

let ADD_ACC_NUM_CONST_W0 = prove
 (`!(x:int64) (z:int64) (k:num) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k
      ==> val x + val(word k:int64) + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  ASM_REAL_ARITH_TAC);;

(* a zero constant limb is the same equation at `word 0' *)
let ADD_ACC_BIT_WORD = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val x + val(word 0:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN REWRITE_TAC[VAL_WORD_0; ADD_CLAUSES] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC);;

(* a sum below its own limb base cannot have produced the top carry *)
let ADD_TOP_FLAG_NONE = prove
 (`!A S E:num (c:bool).
      A = S + E * bitval c /\ S < E /\ A < E ==> ~c`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC);;

(* the whole close, with the limb base as a parameter *)
let ADD_RESIDUE_FOLD = prove
 (`!p K M N S Z E:num (c8:bool) (c13:bool).
      0 < p /\ p + K = E /\ 2 * p <= E /\
      M < p /\ N < p /\
      M + N = S + E * bitval c8 /\
      S + K = Z + E * bitval c13 /\
      S < E /\ Z < E
      ==> (M + N) MOD p = (if c13 then Z else S)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `M + N < E` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `~c8` ASSUME_TAC THENL
   [ MATCH_MP_TAC ADD_TOP_FLAG_NONE THEN
     MAP_EVERY EXISTS_TAC [`M + N:num`; `S:num`; `E:num`] THEN
     ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `M + N = S` ASSUME_TAC THENL
   [ MP_TAC (ASSUME `M + N = S + E * bitval c8`) THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]; ALL_TAC ] THEN
  SUBGOAL_THEN `c13 <=> p <= S` ASSUME_TAC THENL
   [ ASM_CASES_TAC `c13:bool` THENL
      [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`));
        SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) ] THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     REWRITE_TAC[EQ_CLAUSES] THEN ASM_ARITH_TAC;
     ALL_TAC ] THEN
  ASM_CASES_TAC `c13:bool` THENL
   [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `Z = S - p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z + E`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN
     MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC;
     SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `S < p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN
     MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ]);;

(* ------------------------------------------------------------------------- *)
(* Recognition of the two additive chains.                                   *)
(* ------------------------------------------------------------------------- *)

(* constant correction limbs, distinguished from the sum chain by a numeral
   right-hand operand *)
let PAT_ADD_CONST0 =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(k:num)`;;
let PAT_ADD_CONST1 =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(k:num) + &(bitval (b:bool))`;;
let PAT_ADD_CONSTB =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(bitval (b:bool))`;;

(* a limb record is (natural-number equation, carry out, output word, left
   operand word, right operand word, carry in option). *)
let bridge_add_match_sum tag t th =
  let _ = tag in
  try
    let [c;z;x;y;b] =
      BRIDGE_MATCH_BIND PAT_ADD1 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`; `b:bool`] in
    Some (MATCH_MP ADD_ACC_NUM th, c, z, x, y, Some b)
  with Failure _ ->
  try
    let [c;z;x;y] =
      BRIDGE_MATCH_BIND PAT_ADD0 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
    Some (MATCH_MP ADD_ACC_NUM_0 th, c, z, x, y, None)
  with Failure _ -> None;;

let bridge_add_word_of_numeral tag k =
  if not (is_numeral k) then
    failwith (tag ^ ": constant limb is not a numeral");
  mk_comb(`word:num->int64`, k);;

let bridge_add_match_const tag t th =
  try
    let [c;z;x;k;b] =
      BRIDGE_MATCH_BIND PAT_ADD_CONST1 t
        [`c:bool`; `z:int64`; `x:int64`; `k:num`; `b:bool`] in
    let y = bridge_add_word_of_numeral tag k in
    let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
    Some (MATCH_MP ADD_ACC_NUM_CONST_W (CONJ kbound th), c, z, x, y, Some b)
  with Failure _ ->
  try
    let [c;z;x;k] =
      BRIDGE_MATCH_BIND PAT_ADD_CONST0 t
        [`c:bool`; `z:int64`; `x:int64`; `k:num`] in
    let y = bridge_add_word_of_numeral tag k in
    let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
    Some (MATCH_MP ADD_ACC_NUM_CONST_W0 (CONJ kbound th), c, z, x, y, None)
  with Failure _ ->
  try
    let [c;z;x;b] =
      BRIDGE_MATCH_BIND PAT_ADD_CONSTB t
        [`c:bool`; `z:int64`; `x:int64`; `b:bool`] in
    Some (MATCH_MP ADD_ACC_BIT_WORD th, c, z, x, `word 0:int64`, Some b)
  with Failure _ -> None;;

(* order the limbs least-significant first by following the carry in/out chain *)
let bridge_add_order_fold tag recs =
  let rec chain_build remaining prev acc =
    let cands = List.filter
        (fun (_,_,_,_,_,b) -> match b with Some bb -> aconv bb prev | None -> false)
        remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith (tag ^ ": ambiguous chain") in
  let start = List.filter (fun (_,_,_,_,_,b) -> b = None) recs in
  match start with
  | [r] -> let (_,c,_,_,_,_) = r in
           chain_build (List.filter (fun r' -> r' <> r) recs) c [r]
  | _ -> failwith (tag ^ ": no unique first limb");;

let bridge_add_fold_recs tag limbs =
  if limbs = [] then failwith (tag ^ ": empty chain");
  let arr = Array.of_list limbs in
  let n = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(n-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= n then base
    else let (numeq,_,_,_,_,_) = arr.(i) in
         MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ numeq (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, `:int64`) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, `:int64`) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, `:int64`) in
  (xs, ys, ss, lastc, th);;

let bridge_add_fold_chain tag asl matcher =
  let recs = ref [] in
  List.iter
    (fun (_,th) ->
       match matcher tag (concl th) th with
       | Some r -> recs := r :: !recs
       | None -> ())
    asl;
  let limbs = bridge_add_order_fold tag !recs in
  bridge_add_fold_recs tag limbs;;

(* the factor `2 EXP (64 * LENGTH xs)' of a folded telescope *)
let bridge_add_fold_base th =
  let (_, r) = dest_eq (concl th) in
  let (_, prod) = dest_binop `(+):num->num->num` r in
  let (e, _) = dest_binop `(*):num->num->num` prod in e;;

(* evaluate a `2 EXP (64 * LENGTH xs)' term and return `term = numeral' *)
let bridge_add_fold_base_value tag tm =
  let l = REWRITE_CONV[LENGTH] tm in
  let r =
    try NUM_REDUCE_CONV (rand (concl l))
    with Failure _ -> failwith (tag ^ ": cannot evaluate the limb base") in
  TRANS l r;;

let bridge_add_flat bm l =
  let th = BIGNUM_OF_WORDLIST_CONV (bm l) in
  (rand (concl th), th);;

(* ------------------------------------------------------------------------- *)
(* The plan.  Recognition is structural; any shape it cannot justify raises  *)
(* `Failure', and the caller keeps its previous route.                       *)
(* ------------------------------------------------------------------------- *)

let bridge_add_residue_plan (asl) w (pth:thm) : tactic option =
  try
    let tag = "BRIDGE_ADD_RESIDUE" in
    let (lhs, rhs) = dest_eq w in
    let (sum, pt) = dest_binop `(MOD):num->num->num` lhs in
    let (mt, nt) = dest_binop `(+):num->num->num` sum in
    let p0 = pt in
    (* the goal's modulus is the numeral its definition theorem names *)
    let (_, pr) = dest_eq (concl pth) in
    if not (aconv pr p0) then
      failwith (tag ^ ": modulus theorem is not the goal modulus");
    let p_num = dest_numeral p0 in
    (* the two telescopes *)
    let (xs_a, ys_a, ss_a, c8, h_add) =
      bridge_add_fold_chain (tag ^ "(sum)") asl bridge_add_match_sum in
    let (xs_c, ys_c, ss_c, c13, h_cor) =
      bridge_add_fold_chain (tag ^ "(const)") asl bridge_add_match_const in
    (* limb base, read from the sum telescope's own exponent *)
    let etm = bridge_add_fold_base h_add in
    let ebase = bridge_add_fold_base_value tag etm in
    let enum = rand (concl ebase) in
    let e_num = dest_numeral enum in
    let etcm = bridge_add_fold_base h_cor in
    let etcm_base = bridge_add_fold_base_value tag etcm in
    if not (aconv (rand (concl etcm_base)) enum) then
      failwith (tag ^ ": correction chain has a different limb base");
    (* recognition-side arithmetic guards *)
    if not (Num.lt_num p_num e_num) then
      failwith (tag ^ ": modulus is not below the limb base");
    if not (Num.le_num (Num.mult_num (Num.num_of_int 2) p_num) e_num) then
      failwith (tag ^ ": 2*p exceeds the limb base");
    (* flat digit sums and their connection to the goal's own summands *)
    let bm l = mk_comb(`bignum_of_wordlist:int64 list->num`, l) in
    let (mflat, wm0) = bridge_add_flat bm xs_a in
    let (nflat, wn0) = bridge_add_flat bm ys_a in
    let (sflat, ws) = bridge_add_flat bm ss_a in
    let (sflat_c, ws_c) = bridge_add_flat bm xs_c in
    let (tflat, wt) = bridge_add_flat bm ss_c in
    let wm = TRANS wm0 (prove(mk_eq(mflat, mt), ARITH_TAC)) in
    let wn = TRANS wn0 (prove(mk_eq(nflat, nt), ARITH_TAC)) in
    let ws_x = TRANS ws_c (prove(mk_eq(sflat_c, sflat), ARITH_TAC)) in
    let h_add' = REWRITE_RULE[wm; wn; ws; ebase] h_add in
    (* the correction constants sum to the limb base minus the modulus *)
    let wc = prove(mk_eq(bm ys_c, mk_binop `(-):num->num->num` enum p0),
        CONV_TAC (LAND_CONV BIGNUM_OF_WORDLIST_CONV) THEN
        CONV_TAC (DEPTH_CONV WORD_VAL_CONV) THEN
        CONV_TAC (BINOP_CONV NUM_REDUCE_CONV THENC NUM_EQ_CONV)) in
    let h_cor' = REWRITE_RULE[ws_x; wt; wc; etcm_base] h_cor in
    (* both digit sums are below the limb base, by BIGNUM_BOUND *)
    let len_a = prove(
        subst [ss_a, `ll:int64 list`; xs_a, `mm:int64 list`]
          `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
        REWRITE_TAC[LENGTH]) in
    let ka = subst [xs_a, `mm:int64 list`] `LENGTH (mm:int64 list)` in
    let ba = MP (ISPECL [ss_a; ka] BIGNUM_BOUND) len_a in
    let sbound = REWRITE_RULE[ws; ebase] ba in
    let len_c = prove(
        subst [ss_c, `ll:int64 list`; xs_c, `mm:int64 list`]
          `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
        REWRITE_TAC[LENGTH]) in
    let kc = subst [xs_c, `mm:int64 list`] `LENGTH (mm:int64 list)` in
    let bc = MP (ISPECL [ss_c; kc] BIGNUM_BOUND) len_c in
    let tbound = REWRITE_RULE[wt; etcm_base] bc in
    (* the written value is the selector over the two routes *)
    let conds = find_terms is_cond rhs in
    let cond = match conds with
      | c0::_ -> fst (dest_cond c0)
      | [] -> failwith (tag ^ ": no selector in the written value") in
    if not (is_neg cond && aconv (rand cond) c13) then
      failwith (tag ^ ": selector is not the negation of the correction carry");
    let hrhs = prove(mk_eq(rhs, mk_cond(c13, tflat, sflat)),
        ASM_CASES_TAC `c13:bool` THEN
        ASM_REWRITE_TAC[NOT_CLAUSES; COND_CLAUSES] THEN
        ARITH_TAC) in
    let ktm = mk_binop `(-):num->num->num` enum p0 in
    let hk = prove(mk_eq(mk_binop `(+):num->num->num` p0 ktm, enum), ARITH_TAC) in
    (* the ambient range hypotheses *)
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p0) in
    let bound tm =
      try snd (List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith (tag ^ ": missing `x < p' hypothesis") in
    let hm = bound mt and hn = bound nt in
    let limbs = List.length (dest_list ss_a) in
    let note () =
      bridge_slice_note
        "TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=%d radix_bits=%d"
        limbs (64 * limbs);
      bridge_slice_note
        "LEVER modular-projection limbs=%d k=%d result=checked"
        limbs (64 * limbs);
      bridge_slice_note
        "LEVER aggregate-cache result=replaced-by-residue reason=additive-fold";
      bridge_slice_note
        "LEVER carry-certificate result=replaced-by-residue reason=additive-fold";
      bridge_slice_note
        "LEVER hoist result=replaced-by-residue reason=additive-fold" in
    Some (fun g ->
      let r =
        (REWRITE_TAC[hrhs] THEN
         MATCH_MP_TAC
           (ISPECL [p0; ktm; mt; nt; sflat; tflat; enum; c8; c13]
              ADD_RESIDUE_FOLD) THEN
         REPEAT CONJ_TAC THENL
          [ ARITH_TAC;
            ACCEPT_TAC hk;
            ARITH_TAC;
            ACCEPT_TAC hm;
            ACCEPT_TAC hn;
            ACCEPT_TAC h_add';
            ACCEPT_TAC h_cor';
            ACCEPT_TAC sbound;
            ACCEPT_TAC tbound ]) g in
      note ();
      r)
  with Failure msg ->
    bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s" msg;
    bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
      (String.concat "_" (String.split_on_char ' ' msg));
    None;;

(* ------------------------------------------------------------------------- *)
(* Entry points.  `BRIDGE_ADD_REF_ALG_TAC` keeps its name (the emitter's gate
   and the phase marker anchor on it) and now runs the folded residue close;
   the aggregate algebra close is the fallback for an unrecognised shape. *)
(* ------------------------------------------------------------------------- *)

let bridge_add_residue_dispatch tag expand pth (asl,w) =
  let fallback () = bridge_add_ref_alg_close expand (asl,w) in
  match bridge_add_residue_plan asl w pth with
  | Some tac ->
      (try tac (asl,w)
       with Failure msg ->
         bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s"
           (String.concat "_" (String.split_on_char ' ' msg));
         bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
           (String.concat "_" (String.split_on_char ' ' msg));
         fallback ())
  | None -> fallback ();;

let BRIDGE_ADD_RESIDUE_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_attempt_tac
    (bridge_add_residue_dispatch "BRIDGE_ADD_RESIDUE_ALG_TAC" expand pth);;

let BRIDGE_ADD_REF_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_attempt_tac
    (bridge_add_residue_dispatch "BRIDGE_ADD_REF_ALG_TAC" expand pth);;
