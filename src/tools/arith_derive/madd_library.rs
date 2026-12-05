//! The in-answer `madd` lemma library (XCII.160).
//!
//! Every lemma here is proved from the benchmark prelude inside the answer
//! itself; the emitted artifact references no `.bench` file.  The text is
//! inlined by `emit` only for a tactic that carries the `TEKMERION_MADD_STITCH`
//! marker, so add/sub answers are byte-identical.
//!
//! Statements are unchanged from the sealed-capture library (XCII.151/153/156/
//! 157): `ACC_BOUND_3WORD`, `CONV_TRUNC`, `CARRY_TERM`, `BRIDGE_POS`,
//! `TRUNC_SPLIT`, `DIAG_TRUNC`, `REINDEX`/`LEVEL2G`/`PROD2`, `SUM_RECOVER`,
//! `CONJ1`, `EXIT_CARRY(_S)` and their dependencies.  No lemma is weakened and
//! none is imported from an artifact.

pub const MADD_LIBRARY: &str = r##"(* XCII.151 exit-bridge algebra, every lemma proved in the genuine prelude. *)
let LEVELF = prove
 (`!m n s (X:num->num) (Y:num->num).
     nsum {k1 | k1 < (MIN (s + 1) m) - ((s + 1) - n)}
          (\k1. 2 EXP (64 * s) * (X ((s + 1) - n + k1) *
                                  Y (s - ((s + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j = s}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC NSUM_EQ_GENERAL_INVERSES THEN
  MAP_EVERY EXISTS_TAC
   [`\k1:num. ((s + 1) - n + k1, s - ((s + 1) - n + k1)):num#num`;
    `\(i:num,j:num). i - ((s + 1) - n)`] THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM; PAIR_EQ] THEN
  CONJ_TAC THENL
   [REPEAT STRIP_TAC THEN ASM_ARITH_TAC;
    X_GEN_TAC `x:num` THEN STRIP_TAC THEN
    REPEAT CONJ_TAC THENL
     [MAP_EVERY EXISTS_TAC [`(s + 1) - n + x`; `s - ((s + 1) - n + x)`] THEN
      ASM_ARITH_TAC;
      ASM_ARITH_TAC;
      SUBGOAL_THEN `((s + 1) - n + x) + s - ((s + 1) - n + x) = s`
       (fun th -> REWRITE_TAC[th]) THEN ASM_ARITH_TAC]]);;

let LEVEL2G = prove
 (`!m n p g.
     nsum {s | s < p}
       (\s. nsum {i,j | i < m /\ j < n /\ i + j = s} (g:num#num->num))
     = nsum {i,j | i < m /\ j < n /\ i + j < p} g`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {s | s < p}
      (\s. nsum {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\
                      FST x + SND x = s} g)
    = nsum {i,j | i < m /\ j < n /\ i + j < p} g`
   (fun th -> REWRITE_TAC[GSYM th]) THENL
   [MATCH_MP_TAC NSUM_GROUP THEN CONJ_TAC THENL
     [MATCH_MP_TAC FINITE_SUBSET THEN
      EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
      REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
      REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                  IN_CROSS] THEN
      ARITH_TAC;
      REWRITE_TAC[SUBSET; FORALL_IN_IMAGE; FORALL_PAIR_THM;
                  IN_ELIM_PAIR_THM; IN_ELIM_THM] THEN
      REPEAT STRIP_TAC THEN EXISTS_TAC `i + j:num` THEN ASM_ARITH_TAC];
    MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `s:num` THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN
     `{i,j | i < m /\ j < n /\ i + j = s} =
      {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\ FST x + SND x = s}`
     (fun th -> REWRITE_TAC[th]) THENL
     [REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM]
      THEN ASM_ARITH_TAC;
      REWRITE_TAC[IN_ELIM_THM]]]);;

let REINDEX = prove
 (`!m n p (X:num->num) (Y:num->num).
     nsum {x9 | x9 < p}
       (\x9. 2 EXP (64 * x9) *
             nsum {k1 | k1 < (MIN (x9 + 1) m) - ((x9 + 1) - n)}
                  (\k1. X ((x9 + 1) - n + k1) * Y (x9 - ((x9 + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM NSUM_LMUL] THEN
  REWRITE_TAC[LEVELF] THEN
  REWRITE_TAC[LEVEL2G]);;

let PROD2 = prove
 (`!m n (g:num->num->num).
     nsum {i | i < m} (\i. nsum {j | j < n} (\j. g i j)) =
     nsum {i,j | i < m /\ j < n} (\p. g (FST p) (SND p))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`{i:num | i < m}`; `\i:num. {j:num | j < n}`;
                  `g:num->num->num`] NSUM_NSUM_PRODUCT) THEN
  REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN DISCH_TAC THEN
  ASM_SIMP_TAC[ETA_AX] THEN
  MATCH_MP_TAC NSUM_EQ THEN SIMP_TAC[FORALL_PAIR_THM; FST; SND]);;

let BIGPROD = prove
 (`!m n a b (dA:num->num) (dB:num->num).
     a = nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) /\
     b = nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)
     ==> a * b =
         nsum {i,j | i < m /\ j < n}
              (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[GSYM NSUM_RMUL] THEN REWRITE_TAC[GSYM NSUM_LMUL] THEN
  ABBREV_TAC `g = \i:num j:num.
     (2 EXP (64 * i) * dA i) * (2 EXP (64 * j) * dB j)` THEN
  REWRITE_TAC[PROD2] THEN EXPAND_TAC "g" THEN
  MATCH_MP_TAC NSUM_EQ THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; FST; SND] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN REPEAT STRIP_TAC THEN
  REWRITE_TAC[ARITH_RULE `64 * (i + j) = 64 * i + 64 * j`; EXP_ADD] THEN
  ARITH_TAC);;

let TRUNCEQ = prove
 (`!m n p (dA:num->num) (dB:num->num). m + n <= p ==>
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j)) =
    nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `{i,j | i < m /\ j < n /\ i + j < p} = {i,j | i < m /\ j < n}`
   (fun th -> REWRITE_TAC[th]) THEN
  REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ASM_ARITH_TAC);;

let CARRY = prove
 (`!N a b c mem H.
     0 < N /\ a * b < N /\ c < N /\
     N * H + mem = c + a * b /\ mem = (a * b + c) MOD N
     ==> H = (a * b + c) DIV N /\ H < 2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `mem < N` ASSUME_TAC THENL
   [UNDISCH_TAC `mem = (a * b + c) MOD N` THEN DISCH_THEN SUBST1_TAC THEN
    REWRITE_TAC[MOD_LT_EQ_LT] THEN ASM_ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `a * b + c = H * N + mem` ASSUME_TAC THENL
   [UNDISCH_TAC `N * H + mem = c + a * b` THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(a * b + c) DIV N = H` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`a * b + c`; `N:num`; `H:num`; `mem:num`] DIV_UNIQ) THEN
    ANTS_TAC THENL
     [CONJ_TAC THENL [ASM_METIS_TAC[]; ASM_METIS_TAC[]];
      DISCH_THEN ACCEPT_TAC];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [ASM_METIS_TAC[];
    SUBGOAL_THEN `H * N < 2 * N` ASSUME_TAC THENL
     [UNDISCH_TAC `a * b + c = H * N + mem` THEN
      UNDISCH_TAC `a * b < N` THEN UNDISCH_TAC `c < N` THEN
      UNDISCH_TAC `mem < N` THEN ARITH_TAC;
      ASM_METIS_TAC[LT_MULT_RCANCEL]]]);;

(* The truncation congruence (all p), proved with the derived reindex machinery. *)
let TRUNCCONG = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {i,j | i < m /\ j < n}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j)) MOD (2 EXP (64 * p)) =
     nsum {i,j | i < m /\ j < n /\ i + j < p}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j)) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  ABBREV_TAC `ff = \(i,j):num#num. 2 EXP (64 * (i + j)) * (dA i * dB j)` THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n} ff MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p)))
    MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN
    ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n /\ i + j < p} ff MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p} (\x. ff x MOD (2 EXP (64 * p)))
    MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN
    ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p))) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p)))`
   (fun th -> REWRITE_TAC[th]) THEN
  EXPAND_TAC "ff" THEN
  MATCH_MP_TAC NSUM_SUPERSET THEN
  REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ONCE_REWRITE_TAC[IMP_CONJ] THEN SIMP_TAC[] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  REWRITE_TAC[GSYM DIVIDES_MOD] THEN
  MATCH_MP_TAC DIVIDES_RMUL THEN
  MATCH_MP_TAC DIVIDES_EXP_LE_IMP THEN
  REWRITE_TAC[LE_MULT_LCANCEL] THEN ASM_ARITH_TAC);;

(* --- XCII.153 library lemmas used by the exit bridge (from tools/mul_forms_check.ml) --- *)
let DIAG_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `!k. 2 EXP (64 * k) *
        nsum {i,j | i < m /\ j < n /\ i + j = k}
             (\(i,j). dA i * dB j)
        = nsum {i,j | i < m /\ j < n /\ i + j = k}
               (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   (fun th -> REWRITE_TAC[th]) THENL
   [GEN_TAC THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM NSUM_LMUL] THEN
    MATCH_MP_TAC NSUM_EQ THEN
    REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; BETA_THM] THEN
    MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN `64 * k = 64 * (i + j)` (fun th -> REWRITE_TAC[th]) THEN
    ASM_ARITH_TAC;
    MATCH_ACCEPT_TAC (SPEC_ALL LEVEL2G)]);;

(* ------------------------------------------------------------------------- *)
(* T11.27.3  Truncated convolution.                                           *)
(*                                                                            *)
(* S_p = sum_{k<p} B^k * P_k, P_k the diagonal sum of limb products.  Then    *)
(* S_p = a*b (mod B^p), for arbitrary m, n and p.                             *)
(* ------------------------------------------------------------------------- *)

let CONV_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     MOD (2 EXP (64 * p)) =
     (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
      nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
    = nsum {i,j | i < m /\ j < n /\ i + j < p}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   SUBST1_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL DIAG_TRUNC); ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i)) *
    (nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
    = nsum {i,j | i < m /\ j < n}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   ASSUME_TAC THENL
   [MATCH_MP_TAC (SPEC_ALL BIGPROD) THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))`
   ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL TRUNCCONG); ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))` THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]);;

(* The `Z'` form of T11.27.3: adding an accumulator commutes with truncation. *)
let CONV_TRUNC_ADD = prove
 (`!m n p Z (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + Z)
     MOD (2 EXP (64 * p)) =
     ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
       nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + Z)
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  ONCE_REWRITE_TAC[GSYM MOD_ADD_MOD] THEN
  REWRITE_TAC[CONV_TRUNC]);;

(* ------------------------------------------------------------------------- *)
(* T11.27.4  Terminal carry.                                                  *)
(*                                                                            *)
(* If S = a*b and Z + S < 2*B^p then the carry C = (Z+S) div B^p is 0 or 1,   *)
(* its high 64-bit word is 0, its low word is C itself, and the returned low  *)
(* word is (Z+S) mod B^p = lowdigits (Z+S) p.                                 *)
(* ------------------------------------------------------------------------- *)

let CARRY_TERM = prove
 (`!S a b Z p.
     S = a * b /\
     Z + S < 2 * 2 EXP (64 * p)
     ==>
     (Z + S) DIV (2 EXP (64 * p)) < 2 /\
     ((Z + S) DIV (2 EXP (64 * p))) DIV (2 EXP 64) = 0 /\
     ((Z + S) DIV (2 EXP (64 * p))) MOD (2 EXP 64) =
       (Z + S) DIV (2 EXP (64 * p)) /\
     Z + S =
       ((Z + S) DIV (2 EXP (64 * p))) * (2 EXP (64 * p)) +
       ((Z + S) MOD (2 EXP (64 * p))) /\
     lowdigits (Z + S) p = (Z + S) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(2 EXP (64 * p) = 0)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_EQ_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`2 EXP (64 * p)`; `Z + S`; `2`] RDIV_LT_EQ) THEN
    ANTS_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
    DISCH_THEN (fun th -> REWRITE_TAC[th]) THEN
    ONCE_REWRITE_TAC[MULT_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2 EXP 64` ASSUME_TAC THENL
   [MATCH_MP_TAC LTE_TRANS THEN EXISTS_TAC `2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC] THEN
  REPEAT CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    MATCH_MP_TAC DIV_LT THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    MP_TAC (ISPECL [`Z + S`; `2 EXP (64 * p)`] DIVISION) THEN
    ASM_REWRITE_TAC[] THEN DISCH_THEN (ACCEPT_TAC o CONJUNCT1);
    REWRITE_TAC[lowdigits] THEN REFL_TAC]);;

(* ------------------------------------------------------------------------- *)
(* T11.27.5  Terminal bridge.                                                 *)
(*                                                                            *)
(* A positional nsum plus the carried endpoint c equals lowdigits of the full *)
(* product-plus-addend, for arbitrary limb counts and arbitrary destination.  *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_POS = prove
 (`!m n p c (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + c)
     MOD (2 EXP (64 * p)) =
     lowdigits
       ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
         nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + c) p`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[lowdigits] THEN
  MATCH_ACCEPT_TAC (SPEC_ALL CONV_TRUNC_ADD));;

(* --- XCII.156 exit-close arithmetic (proved in the genuine prelude) --- *)
let CONJ1 = prove
 (`!N c S V mem:num.
     mem < N /\ N * V + mem = c + S
     ==> mem = (S + c) MOD N`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(S + c) MOD N = (N * V + mem) MOD N` SUBST1_TAC THENL
   [ASM_REWRITE_TAC[ADD_SYM]; ALL_TAC] THEN
  ONCE_REWRITE_TAC[MULT_SYM] THEN
  REWRITE_TAC[MOD_MULT_ADD] THEN
  CONV_TAC SYM_CONV THEN
  MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]);;

let CARRY_LAST = prove
 (`!N a b c mem h l:num.
     h = 0 /\ N * (2 EXP 64 * h + l) + mem = c + a * b
     ==> N * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `N * (2 EXP 64 * h + l) + mem = c + a * b` THEN
  UNDISCH_TAC `h = 0` THEN DISCH_THEN SUBST1_TAC THEN
  SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; ARITH_RULE `c + a * b:num = a * b + c`]);;

let EXIT_CARRY = prove
 (`!p a b c mem h l:num.
     0 < p /\ a * b < 2 EXP (64 * p) /\ c < 2 EXP (64 * p) /\
     mem = (a * b + c) MOD (2 EXP (64 * p)) /\
     2 EXP (64 * p) * (2 EXP 64 * h + l) + mem = c + a * b
     ==> h = 0 /\
         l = (a * b + c) DIV (2 EXP (64 * p)) /\
         2 EXP (64 * p) * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP (64 * p)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_LT_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p)) /\
                2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                          `mem:num`; `2 EXP 64 * h + l:num`] CARRY) THEN
    ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT2); ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))`
    ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT1); ALL_TAC] THEN
  SUBGOAL_THEN `h = 0` ASSUME_TAC THENL
   [MP_TAC (ARITH_RULE `2 EXP 64 * h + l < 2 ==> h = 0`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `l = (a * b + c) DIV (2 EXP (64 * p))` ASSUME_TAC THENL
   [UNDISCH_TAC `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))` THEN
    UNDISCH_TAC `h = 0` THEN ARITH_TAC;
    ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                        `mem:num`; `h:num`; `l:num`] CARRY_LAST) THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]);;

let SUM_RECOVER = prove
 (`!ptr (d:num->num) k v (s:armstate).
     (\u:num. val (read (memory :> bytes64 (word_add ptr (word (8 * u)))) s)) = d /\
     read (memory :> bytes (ptr,8 * k)) s = v
     ==> nsum {i | i < k} (\i. 2 EXP (64 * i) * d i) = v`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) (SUBST1_TAC o SYM)) THEN
  REWRITE_TAC[BETA_THM] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY; BETA_THM]);;

(* --- XCII.157: the product bound under m+n<=p (addend-bound conjunct) --- *)
let EXP2_LE = prove
 (`!A B:num. A <= B ==> 2 EXP A <= 2 EXP B`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LE_EXP] THEN
  COND_CASES_TAC THENL
   [POP_ASSUM MP_TAC THEN ARITH_TAC;
    DISJ2_TAC THEN ASM_REWRITE_TAC[]]);;

let PROD_BOUND = prove
 (`!a b m n p:num.
     a < 2 EXP (64*m) /\ b < 2 EXP (64*n) /\ m + n <= p
     ==> a * b < 2 EXP (64*p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC LTE_TRANS THEN
  EXISTS_TAC `2 EXP (64*m) * 2 EXP (64*n)` THEN CONJ_TAC THENL
   [MATCH_MP_TAC LT_MULT2 THEN ASM_REWRITE_TAC[];
    REWRITE_TAC[GSYM EXP_ADD] THEN
    MATCH_MP_TAC EXP2_LE THEN
    UNDISCH_TAC `m + n <= p` THEN ARITH_TAC]);;

(* XCII.157: EXIT_CARRY with the truncated pair sum S (not syntactically a*b). *)
let EXIT_CARRY_S = prove
 (`!p a b c S mem h l:num.
     0 < p /\ a*b < 2 EXP(64*p) /\ c < 2 EXP(64*p) /\ S = a*b /\
     mem = (a*b+c) MOD 2 EXP(64*p) /\
     2 EXP(64*p)*(2 EXP 64*h + l) + mem = c + S
     ==> 2 EXP(64*p) * l + mem = a*b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `S = a*b:num`) THEN
  MP_TAC (ISPECL [`p:num`;`a:num`;`b:num`;`c:num`;`mem:num`;`h:num`;`l:num`] EXIT_CARRY) THEN
  ASM_REWRITE_TAC[] THEN
  DISCH_THEN (REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_REWRITE_TAC[]);;

let ACC_BOUND_3WORD = prove
 (`!C z N.
     C <= 2 EXP 128 - 1 /\
     z <= 2 EXP 64 - 1 /\
     N <= 2 EXP 64 - 1
     ==> C + z + N * (2 EXP 64 - 1) EXP 2
           <= 2 EXP 192 - 2 * 2 EXP 128 + 4 * 2 EXP 64 - 3 /\
         C + z + N * (2 EXP 64 - 1) EXP 2 < 2 EXP 192`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `N * (2 EXP 64 - 1) EXP 2 <= (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `C + z + N * (2 EXP 64 - 1) EXP 2
    <= (2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
     [ASM_REWRITE_TAC[];
      MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
       [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [MATCH_MP_TAC LE_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    MATCH_MP_TAC LET_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV]]);;

(* XCII.162: the destination sub-block the exit store writes is contained in
   the whole destination array, so the array's non-overlap with the code and
   source arrays transfers to the single stored limb. *)
let SUBBLOCK_CONTAINED = prove
 (`!z:num p i:num.
     i < p
     ==> contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * i + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC);;
let CONTAINED_SELF = prove
 (`!r:int64#num. contained r r`,
  REWRITE_TAC[CONTAINED; FORALL_PAIR_THM] THEN MESON_TAC[]);;
let SUBBLOCK_NONOVERLAPPING = prove
 (`!regions (a:int64) l (a':int64) l'.
     contained (a',l') (a,l) /\ ALL (nonoverlapping (a,l)) regions
     ==> ALL (nonoverlapping (a',l')) regions`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC ALL_IMP THEN
  EXISTS_TAC `nonoverlapping (a:int64,l)` THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[FORALL_PAIR_THM] THEN
  MAP_EVERY X_GEN_TAC [`b1:int64`; `b2:num`] THEN STRIP_TAC THEN
  MATCH_MP_TAC NONOVERLAPPING_SUBREGIONS THEN
  MAP_EVERY EXISTS_TAC [`a:int64`; `l:num`; `b1:int64`; `b2:num`] THEN
  ASM_REWRITE_TAC[CONTAINED_SELF]);;
"##;
