(* tools/cmadd_library_check.ml -- the `cmadd` x86 answer library (XCII.621-634).
 *
 * These `let ... ;;` phrases are inlined by `arith_derive::cmadd` into the
 * judged `--mode answer` artifact for the decoded sequential two-phase cmadd
 * shape, in source order, joined as a `let ... in` chain.  Every lemma here was
 * kernel-checked with hyps=0, mask=[1,2,3] (see research/receipts/
 * xcii621-cmadd-kernel.md .. xcii633-cmadd-tail-init-close.md).  The library
 * is role-generic; the statement-binding register lists and the route tactic
 * are supplied by the emitter from the decoded statement roles.
 *
 * The script is a source template for the emitter, not a standalone proof of a
 * routine: it expects the benchmark x86state prelude and is compiled only as
 * part of an emitted answer.
 *)
let () = Printexc.record_backtrace true;;
let CMADD_BYTES64_BRIDGE = prove
 (`!base:int64 p (s:x86state).
     read (memory :> bytes (base,8 * p)) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY]);;
let CMADD_BIGNUM_NSUM = prove
 (`!base:int64 p (s:x86state).
     bignum_from_memory (base,p) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))`,
  REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; CMADD_BYTES64_BRIDGE]);;
let () = Printf.printf "H_CMADD_BIGNUM_NSUM_OK\n%!";;
let CMADD_BIGDIGIT_BYTES64 = prove
 (`!base:int64 len i (v:num) (s:x86state).
     read (memory :> bytes (base,8 * len)) s = v /\ i < len
     ==> bigdigit v i =
         val (read (memory :> bytes64 (word_add base (word (8 * i)))) s)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) ASSUME_TAC) THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  ASM_SIMP_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY]);;
let WITHIN_ARRAY_NONOVERLAPPING = prove
 (`!base:int64 p i j:num.
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(i = j)
     ==> nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `i < j` THENL
   [SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * i)):int64,8)
                    ((word (val base + 8 * j)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN REWRITE_TAC[WORD_ADD; WORD_VAL];
    SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * j)):int64,8)
                    ((word (val base + 8 * i)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN
    REWRITE_TAC[WORD_ADD; WORD_VAL] THEN
    REWRITE_TAC[NONOVERLAPPING_SYM]]);;
let CMADD_ORTHOGONAL_BYTES64 = prove
 (`!a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (bytes64 a) (bytes64 b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bytes64] THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_LEFT THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_RIGHT THEN
  REWRITE_TAC[ORTHOGONAL_COMPONENTS_BYTES; DIMINDEX_64] THEN
  UNDISCH_TAC `nonoverlapping (a:int64,8) (b:int64,8)` THEN
  REWRITE_TAC[nonoverlapping; DIMINDEX_64] THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[]);;
let CMADD_MEMORY_BYTES64_ORTHOGONAL = prove
 (`!a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (memory :> bytes64 a) (memory :> bytes64 b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT THEN
  CONJ_TAC THENL
   [ CONV_TAC VALID_COMPONENT_CONV ;
     MATCH_MP_TAC CMADD_ORTHOGONAL_BYTES64 THEN FIRST_ASSUM ACCEPT_TAC ]);;
let CMADD_STORE_STABILITY = prove
 (`!base:int64 p i j v (s:x86state).
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(j = i)
     ==> read (memory :> bytes64 (word_add base (word (8 * j))))
           (write (memory :> bytes64 (word_add base (word (8 * i)))) v s) =
         read (memory :> bytes64 (word_add base (word (8 * j)))) s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `orthogonal_components
      (memory :> bytes64 (word_add base (word (8 * i))))
      (memory :> bytes64 (word_add base (word (8 * j))))` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_MEMORY_BYTES64_ORTHOGONAL THEN
     MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
     ASM_REWRITE_TAC[] THEN ASM_MESON_TAC[] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
  ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[]);;
let CMADD_POINTWISE_FRAME = prove
 (`!base:int64 p i znew:num (s:x86state) (s':x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      read (memory :> bytes64 (word_add base (word (8 * i)))) s' = word znew /\
      (!j:num. j < p /\ ~(j = i)
               ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                   read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p)) s' =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY] THEN
  DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s')` THEN
  SUBGOAL_THEN `f i = 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)`
    ASSUME_TAC THENL
   [EXPAND_TAC "f" THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} f = f i + R`
    (LABEL_TAC "H1") THENL
   [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f = f i + nsum ({j:num | j < p} DELETE i) f`
    (LABEL_TAC "D1") THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `nsum ({j:num | j < p} DELETE i) f = R` ASSUME_TAC THENL
   [SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R` MP_TAC
      THENL
     [MATCH_MP_TAC EQ_TRANS THEN
      EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
       [ONCE_REWRITE_TAC[EQ_SYM_EQ] THEN REMOVE_THEN "D1" MATCH_ACCEPT_TAC;
        REMOVE_THEN "H1" MATCH_ACCEPT_TAC];
      REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN REWRITE_TAC[] THEN
    ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[]);;
let () = Printf.printf "LEM_OLD_OK\n%!";;
let CMADD_WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]]);;
let () = Printf.printf "LEM_WORD_OK\n%!";;
let WITHIN_ARRAY_NONOVERLAPPING_0 = prove
 (`!base:int64 p j:num.
     8 * p < 2 EXP 64 /\ j < p /\ ~(j = 0)
     ==> nonoverlapping (word_add base (word 0),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `nonoverlapping (word_add (base:int64) (word (8 * 0)),8)
                             (word_add (base:int64) (word (8 * j)),8)` MP_TAC THENL
   [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
     EXISTS_TAC `p:num` THEN
     REPEAT CONJ_TAC THENL
      [ ASM_ARITH_TAC ; ASM_ARITH_TAC ; ASM_ARITH_TAC ; ASM_MESON_TAC[] ] ;
     REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]]);;
let () = Printf.printf "LEM_WITHIN_OK\n%!";;
let CMADD_POINTWISE_FRAME_0 = prove
 (`!base:int64 p znew:num (s:x86state) (s':x86state) R.
     0 < p /\
     znew < 2 EXP 64 /\
     read (memory :> bytes64 base) s' = word znew /\
     (!j:num. j < p /\ ~(j = 0)
              ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                  read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
     read (memory :> bytes (base,8 * p)) s =
       val (read (memory :> bytes64 base) s) + R
     ==> read (memory :> bytes (base,8 * p)) s' = znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `znew:num = 2 EXP (64 * 0) * znew` SUBST1_TAC THENL
   [ REWRITE_TAC[ARITH_RULE `64 * 0 = 0`; EXP; MULT_CLAUSES] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`base:int64`; `p:num`; `0:num`; `znew:num`;
             `s:x86state`; `s':x86state`; `R:num`] CMADD_POINTWISE_FRAME) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     ASM_REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0] ;
     FIRST_ASSUM ACCEPT_TAC ;
     ASM_REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; ARITH_RULE `64 * 0 = 0`;
                     WORD_ADD_0; EXP; MULT_CLAUSES]] );;
let () = Printf.printf "LEM_FRAME0_OK\n%!";;
let CMADD_CARRY_ALGEBRA = prove
 (`!B z l h znew d R X c bb:num.
     B = 2 EXP 64 /\ z + l = B * bb + znew /\
     l + B * h = X * c /\ d = z + R
     ==> znew + R + B * (h + bb) = d + c * X`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ z + l = B * bb + znew /\
    l + B * h = X * c /\ d = z + R
    ==> znew + R + B * (h + bb) = d + c * X`));;
let CMADD_NO_BOUND = prove
 (`!pc z p:num.
     nonoverlapping_modulo (2 EXP 64) (pc,128) (z,8 * p) /\ 0 < p
     ==> 8 * p < 2 EXP 64`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `128 + 8 * p <= 2 EXP 64` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `pc:num`; `128`; `z:num`; `8 * p`] NONOVERLAPPING_IMP_SMALL_2) THEN
     REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        CONV_TAC NUM_REDUCE_CONV ;
        CONV_TAC NUM_REDUCE_CONV ;
        ASM_ARITH_TAC ] ;
     ASM_ARITH_TAC ]);;
let () = Printf.printf "LEM_ALG_OK\n%!";;
let CMADD_AC_CLOSE = fun g ->
  let (_,w) = g in
  try
    let (l,r) = dest_eq w in
    ACCEPT_TAC (AC ADD_AC (mk_eq (l,r))) g
  with _ -> Printf.printf "ACCLOSE_FAIL: %s\n%!" (string_of_term w); ALL_TAC g;;
let CMADD_WORD_ADD_WORD = prove
 (`!a b:num. word_add (word a:int64) (word b) = word (a + b)`,
  REWRITE_TAC[WORD_ADD]);;
let () = Printf.printf "H_CMADD_WORD_ADD_WORD_OK\n%!";;
let CMADD_SUB_NEG_BITVAL = prove
 (`!h:int64 (b:bool).
     val h + bitval b < 2 EXP 64
     ==> val (word_sub h (word_neg (word (bitval b):int64))) = val h + bitval b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_sub (h:int64) (word_neg (word (bitval b):int64)) =
                word_add h (word (bitval b))` SUBST1_TAC THENL
   [ CONV_TAC WORD_RULE ;
     ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; DIMINDEX_64; MOD_LT] ]);;
let () = Printf.printf "H_CMADD_SUB_NEG_BITVAL_OK\n%!";;
let CMADD_HIGH_BOUND = prove
 (`!B h L c xj:num.
     B = 2 EXP 64 /\ c < B /\ xj < B /\ L + B * h = c * xj
     ==> h + 1 < B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `1 < B` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBGOAL_THEN `c <= B - 1 /\ xj <= B - 1` STRIP_ASSUME_TAC THENL
   [ ASM_MESON_TAC[ARITH_RULE `!x y:num. x < y ==> x <= y - 1`] ; ALL_TAC ] THEN
  SUBGOAL_THEN `c * xj <= (B - 1) * (B - 1)` ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(B - 1) * (B - 1) < B * (B - 1)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LT_MULT_RCANCEL;
       ARITH_RULE `!B:num. 1 < B ==> B - 1 < B /\ ~(B - 1 = 0)`] ; ALL_TAC ] THEN
  ASM_CASES_TAC `h + 1 < B` THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     SUBGOAL_THEN `B <= h + 1` ASSUME_TAC THENL
      [ ASM_MESON_TAC[NOT_LT] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B - 1 <= h` ASSUME_TAC THENL
      [ ASM_MESON_TAC[ARITH_RULE `!B h:num. B <= h + 1 ==> B - 1 <= h`] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * (B - 1) <= B * h` ASSUME_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * h <= c * xj` ASSUME_TAC THENL
      [ ASM_MESON_TAC[ARITH_RULE `!L t u:num. L + t = u ==> t <= u`] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * (B - 1) <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ ASM_MESON_TAC[LE_TRANS] ; ALL_TAC ] THEN
     ASM_MESON_TAC[NOT_LT] ]);;
let () = Printf.printf "H_CMADD_HIGH_BOUND_OK\n%!";;
let CMADD_PRES_ALGEBRA = prove
 (`!B P Q r m b0 b1 A L h c xj b2 N r11new d Pj Pj1 B0 R B1:num.
     B = 2 EXP 64 /\ Q = P * B /\
     r + m + b0 = B * b1 + A /\
     L + B * h = c * xj /\
     L + A = B * b2 + N /\
     r11new = h + b1 /\
     Pj1 = Pj + P * xj /\
     B0 = P * m + R /\
     B1 = P * N + R /\
     B0 + P * (r + b0) = d + c * Pj
     ==> B1 + Q * (r11new + b2) = d + c * Pj1`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ Q = P * B /\
    r + m + b0 = B * b1 + A /\
    L + B * h = c * xj /\
    L + A = B * b2 + N /\
    r11new = h + b1 /\
    Pj1 = Pj + P * xj /\
    B0 = P * m + R /\
    B1 = P * N + R /\
    B0 + P * (r + b0) = d + c * Pj
    ==> B1 + Q * (r11new + b2) = d + c * Pj1`));;
let () = Printf.printf "H_CMADD_PRES_ALGEBRA_OK\n%!";;
let CMADD_TAIL_ALGEBRA = prove
 (`!B P Q zold znew b0 b1 R MB0 MB3 d ca:num.
     B = 2 EXP 64 /\ Q = P * B /\
     zold + b0 = B * b1 + znew /\
     MB0 = P * zold + R /\ MB3 = P * znew + R /\
     MB0 + P * b0 = d + ca
     ==> MB3 + Q * b1 = d + ca`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ Q = P * B /\
    zold + b0 = B * b1 + znew /\
    MB0 = P * zold + R /\ MB3 = P * znew + R /\
    MB0 + P * b0 = d + ca
    ==> MB3 + Q * b1 = d + ca`));;
let () = Printf.printf "H_CMADD_TAIL_ALGEBRA_OK\n%!";;
let CMADD_BOOL_RWS =
  CONJUNCTS BITVAL_CLAUSES @ CONJUNCTS COND_CLAUSES @
  CONJUNCTS (ARITH_RULE
   `!x:num. x * 1 = x /\ x * 0 = 0 /\ x + 0 = x /\
            (x + 1) + 1 = x + 2 /\ (x + 1) + 0 = x + 1 /\
            (x + 0) + 1 = x + 1 /\ (x + 0) + 0 = x`) @
  [TAUT `(T <=> p) <=> p`; TAUT `(F <=> p) <=> ~p`];;
let CMADD_BOOL_CASE_TAC = fun v ->
  ASM_CASES_TAC v THENL
   [ UNDISCH_THEN v (fun th ->
       SUBST_ALL_TAC (EQT_INTRO th) THEN
       RULE_ASSUM_TAC(REWRITE_RULE CMADD_BOOL_RWS) THEN
       REWRITE_TAC CMADD_BOOL_RWS) ;
     UNDISCH_THEN (mk_neg v) (fun th ->
       SUBST_ALL_TAC (EQF_INTRO th) THEN
       RULE_ASSUM_TAC(REWRITE_RULE CMADD_BOOL_RWS) THEN
       REWRITE_TAC CMADD_BOOL_RWS) ];;
let CMADD_TRY_ACCEPT = fun g ->
  try FIRST_ASSUM ACCEPT_TAC g
  with e -> (Printf.printf "HYPMISS: %s\n%!" (string_of_term (snd g)); ALL_TAC g);;
let CMADD_SNEXT_BOUND_HARD = prove
 (`!B r c0 z h l c x r1:num.
     B = 2 EXP 64 /\ r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     r1 + B = r + z + c0 /\ r1 < B /\ B <= l + r1
     ==> h + 2 < B`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_CASES_TAC `h + 2 < B` THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     SUBGOAL_THEN `h + 2 = B` (LABEL_TAC "HEQ") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `c * x <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC] ; ALL_TAC ] THEN
     SUBGOAL_THEN `l + B * h <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `l + B * h = c * x` (fun th -> REWRITE_TAC[th]) THENL
         [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `B - 1 = h + 1 /\ (B:num) = h + 2` (LABEL_TAC "BEQ") THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(h + 1) * (h + 1) = (h + 2) * h + 1` (LABEL_TAC "POLY") THENL
      [ MATCH_ACCEPT_TAC (NUM_RING `(h + 1) * (h + 1) = (h + 2) * h + 1`) ; ALL_TAC ] THEN
     SUBGOAL_THEN `(B - 1) * (B - 1) = B * h + 1` (LABEL_TAC "IDENT") THENL
      [ USE_THEN "BEQ" (fun beq -> REWRITE_TAC(CONJUNCTS beq)) THEN
        USE_THEN "POLY" ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `l + B * h <= B * h + 1` ASSUME_TAC THENL
      [ USE_THEN "IDENT" (fun ident -> REWRITE_TAC[SYM ident]) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `l <= 1` ASSUME_TAC THENL
      [ MATCH_MP_TAC (SPECL [`l:num`; `B * h:num`]
          (ARITH_RULE `!l t:num. l + t <= t + 1 ==> l <= 1`)) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `r1 + 2 <= B` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_ARITH_TAC ]);;
let () = Printf.printf "H_CMADD_SNEXT_BOUND_HARD_OK\n%!";;
let CMADD_SNEXT_BOUND = prove
 (`!B r c0 z h l c x r1 (b1:bool) (cf:bool).
     B = 2 EXP 64 /\
     r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     (b1 <=> B <= r + z + c0) /\
     r1 + B * bitval b1 = r + z + c0 /\ r1 < B /\
     (cf <=> B <= l + r1)
     ==> (h + bitval b1) + bitval cf < B`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  CMADD_BOOL_CASE_TAC `b1:bool` THENL
   [ CMADD_BOOL_CASE_TAC `cf:bool` THENL
      [ REWRITE_TAC[ARITH_RULE `!x:num. (x + 1) + 1 = x + 2`] THEN
        MATCH_MP_TAC (ISPECL [`B:num`; `r:num`; `c0:num`; `z:num`; `h:num`; `l:num`; `c:num`; `x:num`; `r1:num`] CMADD_SNEXT_BOUND_HARD) THEN
        REPEAT CONJ_TAC THENL
         [ CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ] ;
        SUBGOAL_THEN `bitval cf <= 1` ASSUME_TAC THENL
         [ MATCH_ACCEPT_TAC (ISPEC `cf:bool` BITVAL_BOUND) ; ASM_ARITH_TAC ] ] ;
     SUBGOAL_THEN `bitval cf <= 1` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (ISPEC `cf:bool` BITVAL_BOUND) ; ASM_ARITH_TAC ] ]);;
let () = Printf.printf "H_CMADD_SNEXT_BOUND_OK\n%!";;
let CMADD_STORE_STABILITY_CROSS = prove
 (`!a:int64 b:int64 v (s:x86state).
     nonoverlapping (a,8) (b,8)
     ==> read (memory :> bytes64 b) (write (memory :> bytes64 a) v s) =
         read (memory :> bytes64 b) s`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `orthogonal_components (memory :> bytes64 a) (memory :> bytes64 b)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_MEMORY_BYTES64_ORTHOGONAL THEN FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
  ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[]);;
let () = Printf.printf "H_CMADD_STORE_STABILITY_CROSS_OK\n%!";;
let CMADD_LIMBS_NONOVERLAPPING_CROSS = prove
 (`!x z n p l k:num.
     nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p) /\
     l < n /\ k < p
     ==> nonoverlapping ((word_add (word x) (word (8 * l))):int64,8)
                       ((word_add (word z) (word (8 * k))):int64,8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[GSYM WORD_ADD; GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
  MATCH_MP_TAC (ISPECL [`2 EXP 64`; `x:num`; `8 * n`; `z:num`; `8 * p`;
       `x + 8 * l`; `8`; `z + 8 * k`; `8`] NONOVERLAPPING_MODULO_SUBREGIONS) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     MATCH_MP_TAC CONTAINED_MODULO_SIMPLE THEN SIMPLE_ARITH_TAC ;
     MATCH_MP_TAC CONTAINED_MODULO_SIMPLE THEN SIMPLE_ARITH_TAC ]);;
let () = Printf.printf "H_CROSS_OK\n%!";;
let CMADD_BIGNUM_SPLIT_LIMB = prove
 (`!base:int64 p j (s:x86state).
     j < p ==>
     bignum_from_memory (base,p) s =
       2 EXP (64 * j) *
       val(read (memory :> bytes64 (word_add base (word (8 * j)))) s) +
       (bignum_from_memory (base,j) s +
        2 EXP (64 * (j + 1)) *
        bignum_from_memory (word_add base (word (8 * (j + 1))), p - (j + 1)) s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPECL [`base:int64`; `j:num`; `p - j:num`; `s:x86state`]
    BIGNUM_FROM_MEMORY_SPLIT) THEN
  SUBGOAL_THEN `j + (p - j) = p` (fun th -> REWRITE_TAC[th]) THENL
   [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (ISPECL [`word_add base (word (8 * j)):int64`; `1`; `p - j - 1`;
                  `s:x86state`] BIGNUM_FROM_MEMORY_SPLIT) THEN
  SUBGOAL_THEN `1 + (p - j - 1) = p - j` (fun th -> REWRITE_TAC[th]) THENL
   [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `word_add (word_add base (word (8 * j))) ((word (8 * 1)):int64) =
                word_add base ((word (8 * (j + 1))):int64)` (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[ARITH_RULE `8 * 1 = 8`] THEN
     REWRITE_TAC[GSYM WORD_ADD_ASSOC] THEN
     REWRITE_TAC[GSYM WORD_ADD] THEN
     AP_TERM_TAC THEN AP_TERM_TAC THEN
     REWRITE_TAC[ARITH_RULE `!j:num. 8 * j + 8 = 8 * (j + 1)`] ;
     ALL_TAC ] THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY_SING] THEN
  DISCH_THEN (LABEL_TAC "S2") THEN
  DISCH_THEN (LABEL_TAC "S1") THEN
  SUBGOAL_THEN `2 EXP (64 * (j + 1)) = 2 EXP (64 * j) * 2 EXP 64`
    (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (j + 1) = 64 * j + 64`; EXP_ADD] ;
     ALL_TAC ] THEN
  USE_THEN "S1" (fun s1 ->
  USE_THEN "S2" (fun s2 ->
    REWRITE_TAC[s1; s2; ARITH_RULE `64 * 1 = 64`;
      ARITH_RULE `!p j:num. p - j - 1 = p - (j + 1)`] THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_ASSOC] THEN
    CMADD_AC_CLOSE)));;
let () = Printf.printf "H_CMADD_BIGNUM_SPLIT_LIMB_OK\n%!";;
let CMADD_FLIP_WRITES_TAC = fun g ->
  Printf.printf "FLIP_START\n%!";
  ((RULE_ASSUM_TAC (fun th -> try
     let l,r = dest_eq(concl th) in
     if is_var r && is_const(fst(strip_comb l)) &&
        fst(dest_const(fst(strip_comb l))) = "write"
     then SYM th else th with _ -> th))
  THEN ASM_REWRITE_TAC[] THEN (fun g -> Printf.printf "FLIP_ASM\n%!"; ALL_TAC g) THEN
  READ_OVER_WRITE_ORTHOGONAL_TAC) g;;
let CMADD_LABEL_SUFFIX_TAC = fun lbl g ->
  let (asl,_) = g in
  let has_const s t =
    try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = s with _ -> false) t); true
    with _ -> false in
  let is_suff th =
    try
      let (_,bod) = dest_forall (concl th) in
      let (_,con) = dest_imp bod in
      has_const "bigdigit" con && has_const "read" con
    with _ -> false in
  let th = snd (find (fun p -> is_suff (snd p)) asl) in
  Printf.printf "SUFF_FOUND: %s\n%!" (string_of_term (concl th));
  LABEL_TAC lbl th g;;
let () = Printf.printf "HELPERS_NEW_OK\n%!";;


let X86_STEP_KEEP_TAC = fun th sname regs ->
  X86_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC);;
let X86_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums;;
let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`];;
let CMADD_MARK = fun s -> (fun g -> Printf.printf "MARK %s\n%!" s; ALL_TAC g);;
let CMADD_CHK = fun nm tac -> fun g ->
  let gs = tac g in
  let (_,gl,_) = gs in
  if gl <> [] then Printf.printf "CHK_EXTRA %s n=%d first=%s\n%!" nm (List.length gl) (string_of_term (snd (List.hd gl)));
  gs;;
let CMADD_PRINT_GOAL = fun s -> fun g -> let (_,w) = g in Printf.printf "GOAL %s: %s\n%!" s (string_of_term w); ALL_TAC g;;
let CMADD_ASM_EXACT = fun g -> let (asl,w) = g in
  let th = try snd (find (fun p -> try aconv (concl (snd p)) w with _ -> false) asl)
    with Failure _ -> Printf.printf "ASM_EXACT_MISS: %s\n%!" (string_of_term w); raise (Failure "ASM_EXACT_MISS") in
  ACCEPT_TAC th g;;
let CMADD_PRINT_ASM_CONST = fun c -> fun g ->
  let (asl,_) = g in
  List.iter (fun (nm,th) ->
    let tm = concl th in
    let has = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true
      with _ -> false in
    if has then Printf.printf "ASM[%s]: %s\n%!" nm (string_of_term tm)) asl;
  ALL_TAC g;;
let CMADD_CONTR_EQ_TAC = fun pat -> fun g ->
  let (asl,w) = g in
  let pos = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
  let neg = snd (find (fun p -> try concl (snd p) = mk_neg pat with _ -> false) asl) in
  ACCEPT_TAC (CONTR w (MP (NOT_ELIM neg) pos)) g;;
let CMADD_DISCARD_OLD_STATES_TAC = fun g ->
  let states = List.map (fun n -> mk_var("s" ^ string_of_int n, `:x86state`))
                        [0;1;2;3;4;5;6;7;8;9] in
  DISCARD_ASSUMPTIONS_TAC (fun th ->
    let tm = concl th in
    List.exists (fun v -> vfree_in v tm) states) g;;
