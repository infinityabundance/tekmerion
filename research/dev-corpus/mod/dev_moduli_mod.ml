(* XCII.598 private digit-serial mod corpus moduli.
   n = 2^(64L) - C (C odd), so B^L == C (mod n). *)
open Hol_lib;;
open X25_prelude_x86;;
open X25_bridge;;

let n_dev_c1_n4 = new_definition `n_dev_c1_n4 = 115792089237316195423570985008687907853269984665640564039457584007913129639935`;;
let n_dev_c3_n4 = new_definition `n_dev_c3_n4 = 115792089237316195423570985008687907853269984665640564039457584007913129639933`;;
let n_dev_c1_n6 = new_definition `n_dev_c1_n6 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306815`;;
let n_dev_c3_n6 = new_definition `n_dev_c3_n6 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306813`;;
let n_dev_c1_n8 = new_definition `n_dev_c1_n8 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084095`;;
let n_dev_c3_n8 = new_definition `n_dev_c3_n8 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084093`;;

(* The digit recurrence for the corpus body, parameterised by the
   decoded B and C and the body's fold equations.  If E = B EXP L,
   m * B + d = tlo + thi * E, tlo + thi * C = w + h * E, and
   w2 = w + h * C, then (m*B+d) MOD (E-C) = w2 MOD (E-C). *)
let DEV_DIGIT_RECURRENCE = prove(
  `!B L C m d tlo thi h w w2.
      m * B + d = tlo + thi * (B EXP L) /\
      tlo + thi * C = w + h * (B EXP L) /\
      w2 = w + h * C /\
      C <= B EXP L
      ==> (m * B + d) MOD ((B EXP L) - C) =
          w2 MOD ((B EXP L) - C)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
    `(m * B + d) + (thi + h) * C = w2 + (thi + h) * (B EXP L)`
    ASSUME_TAC THENL
   [REWRITE_TAC[RIGHT_ADD_DISTRIB] THEN ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN
    `(thi + h) * (B EXP L) =
     (thi + h) * C + (thi + h) * ((B EXP L) - C)`
    SUBST_ALL_TAC THENL
   [REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN
    AP_TERM_TAC THEN ASM_ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
    `m * B + d = w2 + (thi + h) * ((B EXP L) - C)`
    SUBST1_TAC THENL
   [MATCH_MP_TAC
      (SPEC `(thi + h) * C`
        (ARITH_RULE
          `!x (a:num) b y. a + x = b + (x + y) ==> a = b + y`)) THEN
    ASM_REWRITE_TAC[];
    REWRITE_TAC[MOD_MULT_ADD]]);;

(* The one-digit transport: highdigits n i = B*highdigits n (i+1) + bigdigit n i. *)
let DEV_HIGHDIGIT_STEP = prove(
  `!n i. highdigits n i =
          2 EXP 64 * highdigits n (i + 1) + bigdigit n i`,
  ACCEPT_TAC HIGHDIGITS_STEP);;

(* The loaded word is bigdigit n i. *)
let DEV_BIGDIGIT_READ = prove(
  `!a k s i. i < k
      ==> bigdigit (bignum_from_memory (a,k) s) i =
          val (read (memory :> bytes64 (word_add a (word (8 * i)))) s)`,
  REPEAT STRIP_TAC THEN
  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
  ASM_REWRITE_TAC[]);;

(* The correction: if E is the limb base and n = E-C, one masked
   conditional subtraction of C returns w2 MOD n for w2 < 2n. *)
let DEV_CORRECTION = prove(
  `!E C w2. C <= E /\ w2 < 2 * (E - C)
      ==> (if E <= w2 + C then (w2 + C) - E else w2) =
          w2 MOD (E - C)`,
  REPEAT STRIP_TAC THEN
  MP_TAC (ISPECL [`w2:num`; `E - C:num`] MOD_CASES) THEN
  ANTS_TAC THENL [ASM_ARITH_TAC; DISCH_THEN SUBST1_TAC] THEN
  ASM_CASES_TAC `w2 < E - C` THEN ASM_REWRITE_TAC[] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[NOT_LT]) THEN
  ASM_CASES_TAC `E <= w2 + C` THEN ASM_ARITH_TAC);;

(* XCII.598e: the borrow+correction telescope for the L=4, C=1 step.
   Given the +C and borrow-chain limb equations (nat plus forms) and
   `mask + c19 = 1`, `c26 = 0`, the four final limbs reconstruct
   `fin + n*c19 = w2` (n = 2^256-1).  Concrete powers keep it linear; note
   `ARITH_TAC` proves the implication directly (do NOT strip first). *)
let DEV_CORR_TELESCOPE = prove(
  `!s12 s13 s14 s15 s16 s17 s18 s19 s23 s24 s25 s26 mask
     c16 c17 c18 c19 c23 c24 c25 c26.
      s16 + 18446744073709551616 * c16 = s12 + 1 /\
      s17 + 18446744073709551616 * c17 = s13 + c16 /\
      s18 + 18446744073709551616 * c18 = s14 + c17 /\
      s19 + 18446744073709551616 * c19 = s15 + c18 /\
      s23 + mask = s16 + 18446744073709551616 * c23 /\
      s24 + c23 = s17 + 18446744073709551616 * c24 /\
      s25 + c24 = s18 + 18446744073709551616 * c25 /\
      s26 + c25 = s19 + 18446744073709551616 * c26 /\
      mask + c19 = 1 /\ c26 = 0
      ==> (s23 + 18446744073709551616 * s24
           + 340282366920938463463374607431768211456 * s25
           + 6277101735386680763835789423207666416102355444464034512896 * s26)
          + 115792089237316195423570985008687907853269984665640564039457584007913129639935 * c19
        = (s12 + 18446744073709551616 * s13
           + 340282366920938463463374607431768211456 * s14
           + 6277101735386680763835789423207666416102355444464034512896 * s15)`,
  ARITH_TAC);;

(* XCII.602: the real->num transfer (parser, typed failures, dependency filter,
   six shape lemmas, `DEV_TRANSFER_ALL`) lives in the shared, architecture-
   neutral library `research/dev-corpus/shared/x25_bridge.ml` (`X25_bridge`).
   It is opened above and linked alongside this module; nothing is duplicated
   here.  The mod-specific lemmas below are the only neighbours it needs. *)

(* XCII.598i: word-add carry split.  For two 64-bit words the low limb plus
   B times the true carry equals the sum.  This is the word-level fact the
   fold-2 bridge needs (the 18 DESUM equations alone cannot supply it). *)
let DEV_WORDADD_SPLIT = prove(
  `!(x:int64) (y:int64).
     val (word_add x y) +
     18446744073709551616 * ((val x + val y) DIV 18446744073709551616)
     = val x + val y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[VAL_WORD_ADD; DIMINDEX_64] THEN
  MP_TAC (SPECL [`val(x:int64)+val(y:int64)`; `18446744073709551616`]
          (CONJUNCT1 DIVISION_SIMP)) THEN
  REWRITE_TAC[MULT_SYM] THEN ARITH_TAC);;

(* XCII.607: the weighted carry-chain telescope, built mechanically.
   Given n carry equations `a_i + B * k_i = b_i + prev_i` (with prev_0 the
   incoming carry and prev_i = k_{i-1}), scale equation i by B^i, add, and
   cancel the common internal carry terms.  The only decision procedure used
   is `NUM_REDUCE_CONV` on the ground numeral arithmetic `i + 1`; the weighted
   combination is formed by `AP_TERM`/`MK_COMB`, distribution and associativity,
   and the common summands are removed by `NUM_CANCEL_CONV`.  No monolithic
   `ARITH_TAC`/`REAL_ARITH`/`MESON_TAC` is applied to the expanded goal. *)
let DEV_EXP_MUL = prove(
  `!B (m:num). (B EXP m) * B = B EXP (m + 1)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[EXP_ADD; EXP_1]);;

let dev_add_tm = `(+) : num -> num -> num` ;;
let dev_mul_tm = `(*) : num -> num -> num` ;;
let dev_exp_tm = `(EXP) : num -> num -> num` ;;
let dev_eq_tm = `(=) : num -> num -> bool` ;;
let dev_mk_add a b = mk_binop dev_add_tm a b ;;
let dev_mk_mul a b = mk_binop dev_mul_tm a b ;;
let dev_mk_exp a b = mk_binop dev_exp_tm a b ;;
let dev_mk_eq a b = mk_binop dev_eq_tm a b ;;
let dev_pow B i = dev_mk_exp B (mk_small_numeral i) ;;

let dev_powstep B i =
  let th = SPECL [B; mk_small_numeral i] DEV_EXP_MUL in
  let numeq = EQT_ELIM
    (NUM_REDUCE_CONV
       (dev_mk_eq (dev_mk_add (mk_small_numeral i) (mk_small_numeral 1))
                  (mk_small_numeral (i + 1)))) in
  REWRITE_RULE[numeq] th ;;

let dev_scale_eq B i th =
  let p = dev_pow B i in
  let scaled = AP_TERM (mk_comb(dev_mul_tm, p)) th in
  let scaled = REWRITE_RULE [LEFT_ADD_DISTRIB; MULT_ASSOC] scaled in
  let scaled = REWRITE_RULE [dev_powstep B i] scaled in
  REWRITE_RULE [EXP_1] scaled ;;

let dev_add_eq th1 th2 =
  MK_COMB (AP_TERM dev_add_tm th1, th2) ;;

(* Mechanically combine a contiguous carry chain.  Equation i has the shape
   `lhs_i + B * carry_i = rhs_i + prev_i`, with `prev_0` the incoming carry and
   `prev_i = carry_{i-1}` for i > 0.  Returns the telescoped equation with the
   final carry `carry_{n-1}` and incoming carry `prev_0` retained. *)
let dev_weighted_carry_chain B eqs =
  let decompose th =
    let l, r = dest_eq (concl th) in
    let li, lmul = dest_binop dev_add_tm l in
    let bi, ci = dest_binop dev_mul_tm lmul in
    if bi <> B then failwith "carry: base mismatch";
    let ri, prev = dest_binop dev_add_tm r in
    (li, ci, ri, prev) in
  match eqs with
  | [] -> failwith "carry: no equations"
  | e0 :: rest0 ->
      let (_, c0, _, _) = decompose e0 in
      let rec loop cur i prev_carry rest =
        match rest with
        | [] -> cur
        | ei :: tl ->
            let (_, ci, _, previ) = decompose ei in
            if previ <> prev_carry then failwith "carry: chain discontinuity";
            let si = dev_scale_eq B i ei in
            let comb = dev_add_eq cur si in
            let cur' = CONV_RULE NUM_CANCEL_CONV comb in
            loop cur' (i + 1) ci tl in
      loop e0 1 c0 rest0 ;;

let DEV_WEIGHTED_CARRY_TELESCOPE =
  let B = `B:num` in
  let ant =
    `(v0:num) + (B:num) * (c0:num) = (u0:num) + (c:num) /\
     (v1:num) + (B:num) * (c1:num) = (u1:num) + (c0:num) /\
     (v2:num) + (B:num) * (c2:num) = (u2:num) + (c1:num) /\
     (v3:num) + (B:num) * (c3:num) = (u3:num) + (c2:num)` in
  let target =
    `(v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
       + ((B:num) EXP 3) * (v3:num) + ((B:num) EXP 4) * (c3:num)
     = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
       + ((B:num) EXP 3) * (u3:num) + (c:num)` in
  let h = ASSUME ant in
  let eq0 = CONJUNCT1 h in
  let h1 = CONJUNCT2 h in
  let eq1 = CONJUNCT1 h1 in
  let h2 = CONJUNCT2 h1 in
  let eq2 = CONJUNCT1 h2 in
  let eq3 = CONJUNCT2 h2 in
  let res = dev_weighted_carry_chain B [eq0; eq1; eq2; eq3] in
  let lcur, rcur = dest_eq (concl res) in
  let ltgt, rtgt = dest_eq target in
  let lth = AC ADD_AC (dev_mk_eq ltgt lcur) in
  let rth = AC ADD_AC (dev_mk_eq rcur rtgt) in
  let eth = TRANS lth (TRANS res rth) in
  let imp = DISCH ant eth in
  let vlist = List.map (fun s -> mk_var(s,`:num`))
    ["B";"v0";"v1";"v2";"v3";"u0";"u1";"u2";"u3";"c";"c0";"c1";"c2";"c3"] in
  GENL vlist imp ;;

(* XCII.607: terminal-carry condition.  The bounds below are the weighted-sum
   bounds the fold-2 bridge supplies (F1 < E and w1 + c10 < E in XCII.598
   section 18.1), not the weaker limb bounds.  The literal limb-only form with
   `c < B` is not valid: e.g. for B = 2, v_i = 0, u_i = 1, c = 1 and
   c0 = c1 = c2 = c3 = 1 satisfy every hypothesis yet c3 = 1.  The extra
   headroom in `u0 + B*u1 + B^2*u2 + B^3*u3 + c` can reach B^4. *)
let DEV_EXP4_POS =
  let B = `B:num` in
  let h = ASSUME `1 < (B:num)` in
  let hpos = MP (SPEC B (ARITH_RULE `!B:num. 1 < B ==> 0 < B`)) h in
  let hne = EQ_MP (SPEC B LT_NZ) hpos in
  let neq40 = NUM_REDUCE_CONV
    (dev_mk_eq (mk_small_numeral 4) (mk_small_numeral 0)) in
  let eql = REWRITE_RULE[neq40; OR_CLAUSES]
    (SPECL [mk_small_numeral 4; B] EXP_LT_0) in
  let hpos4 = EQ_MP (SYM eql) hne in
  GEN B (DISCH `1 < (B:num)` hpos4) ;;

let DEV_CARRY_ZERO_MULT =
  let E = `E:num` and c = `c:num` in
  let h = ASSUME `0 < (E:num) /\ (E:num) * (c:num) < (E:num)` in
  let hlt = CONJUNCT2 h in
  let eq = REWRITE_RULE[MULT_CLAUSES]
    (SPECL [E; c; mk_small_numeral 1] LT_MULT_LCANCEL) in
  let lt1 = CONJUNCT2 (EQ_MP eq hlt) in
  let hz = MP (SPEC c (ARITH_RULE `!c:num. c < 1 ==> c = 0`)) lt1 in
  GENL [E; c]
    (DISCH `0 < (E:num) /\ (E:num) * (c:num) < (E:num)` hz) ;;

let DEV_CARRY_ZERO_BOUND =
  let E = `E:num` and V = `V:num` and W = `W:num` and c = `c:num` in
  let x = dev_mk_mul E c in
  let ant =
    `0 < (E:num) /\ (V:num) < (E:num) /\ (W:num) < (E:num) /\
     (V:num) + (E:num) * (c:num) = (W:num)` in
  let h = ASSUME ant in
  let hE = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let hV = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let hW = CONJUNCT1 r2 in
  let heq = CONJUNCT2 r2 in
  let hle = MP (SPECL [V; x; W]
    (ARITH_RULE `!v x w:num. v + x = w ==> x <= w`)) heq in
  let hlt = MP (SPECL [x; W; E] LET_TRANS) (CONJ hle hW) in
  let hz = MP (SPECL [E; c] DEV_CARRY_ZERO_MULT) (CONJ hE hlt) in
  GENL [E; V; W; c] (DISCH ant hz) ;;

let DEV_TERMINAL_CARRY_ZERO =
  let B = `B:num` in
  let ant =
    `1 < (B:num) /\
     ((v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
        + ((B:num) EXP 3) * (v3:num)) < ((B:num) EXP 4) /\
     ((u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
        + ((B:num) EXP 3) * (u3:num) + (c:num)) < ((B:num) EXP 4) /\
     (v0:num) + (B:num) * (c0:num) = (u0:num) + (c:num) /\
     (v1:num) + (B:num) * (c1:num) = (u1:num) + (c0:num) /\
     (v2:num) + (B:num) * (c2:num) = (u2:num) + (c1:num) /\
     (v3:num) + (B:num) * (c3:num) = (u3:num) + (c2:num)` in
  let tel_tm =
    `((v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
        + ((B:num) EXP 3) * (v3:num)) + (((B:num) EXP 4) * (c3:num))
     = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
        + ((B:num) EXP 3) * (u3:num) + (c:num)` in
  let h = ASSUME ant in
  let hB = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let hV = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let hW = CONJUNCT1 r2 in
  let r3 = CONJUNCT2 r2 in
  let eq0 = CONJUNCT1 r3 in
  let r4 = CONJUNCT2 r3 in
  let eq1 = CONJUNCT1 r4 in
  let r5 = CONJUNCT2 r4 in
  let eq2 = CONJUNCT1 r5 in
  let eq3 = CONJUNCT2 r5 in
  let tel = dev_weighted_carry_chain B [eq0; eq1; eq2; eq3] in
  let lcur, rcur = dest_eq (concl tel) in
  let ltgt, rtgt = dest_eq tel_tm in
  let lth = AC ADD_AC (dev_mk_eq ltgt lcur) in
  let rth = AC ADD_AC (dev_mk_eq rcur rtgt) in
  let tel_eq = TRANS lth (TRANS tel rth) in
  let (vt, eterm) = dest_binop dev_add_tm ltgt in
  let (et, c3t) = dest_binop dev_mul_tm eterm in
  let wt = rtgt in
  let hEpos = MP (SPEC B DEV_EXP4_POS) hB in
  let prem = CONJ hEpos (CONJ hV (CONJ hW tel_eq)) in
  let hz = MP (SPECL [et; vt; wt; c3t] DEV_CARRY_ZERO_BOUND) prem in
  let imp = DISCH ant hz in
  let vlist = List.map (fun s -> mk_var(s,`:num`))
    ["B";"v0";"v1";"v2";"v3";"u0";"u1";"u2";"u3";"c";"c0";"c1";"c2";"c3"] in
  GENL vlist imp ;;

