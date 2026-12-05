(* tools/mul_forms_check.ml -- the multiply-accumulate algebra as parameterised
 * library lemmas (T11.27.2, T11.27.3, T11.27.4, T11.27.5).
 *
 * These are NOT `madd` patches.  Each statement is for arbitrary limb counts
 * (`m`, `n`) and an arbitrary destination length (`p`), so `cmadd`, the generic
 * `mul`/`sqr` paths and the Montgomery loops can reuse them.  Every theorem is
 * proved here from the prelude definitions (no porting, no CHEAT_TAC, no
 * mk_thm); the report at the end asserts `hyps=0` and the standard axiom mask
 * `[1,2,3]` (ETA_AX / SELECT_AX / INFINITY_AX) for each one.
 *
 * Carrier `num`, radix `B = 2^64`.  The positional weight of a limb index `i`
 * is `2 EXP (64 * i)`, which is the benchmark's own `lowdigits`/`bignum_from_memory`
 * radix.  The plain stamped image does not preload `common/bignum.ml` (it is a
 * word/memory library), so `lowdigits` is re-declared below from the *identical*
 * equation it has in the prelude:
 *
 *   lowdigits n i = n MOD (2 EXP (64 * i))
 *
 * The printable form of every term is therefore unchanged (the constant is
 * printed `lowdigits`), and the digests are stable against the prelude binder.
 *
 * What is proved:
 *
 *   ACC_BOUND_3WORD  (T11.27.2)  C + z + N*(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3
 *                                 for C<=B^2-1, z<=B-1, N<=B-1.  No m+n<=p.
 *   DIAG_TRUNC                   the diagonal grouping of a truncated convolution
 *                                 equals the truncated double sum.
 *   CONV_TRUNC       (T11.27.3)  S_p = sum_{k<p} B^k P_k satisfies
 *                                 S_p = a*b (mod B^p).
 *   CONV_TRUNC_ADD               hence (Z + S_p) = (Z + a*b) (mod B^p).
 *   CARRY_TERM       (T11.27.4)  if S=a*b and Z+S < 2B^p, the carry C=(Z+S) div B^p
 *                                 is 0 or 1, its high word is 0, its low word is C,
 *                                 and the returned low word is (Z+S) mod B^p.
 *   BRIDGE_POS       (T11.27.5)  (S_p + c) = lowdigits (a*b + c) p, any lengths.
 *
 * XCII.164 (T11.30.5) makes this script the canonical source of the in-answer
 * `madd` library.  The reindex/carry lemmas the exit stitch cites are added
 * here (`LEVELF`, `REINDEX`, `TRUNCEQ`, `CARRY`, `CARRY_LAST`, `EXIT_CARRY`,
 * `EXP2_LE`, `PROD_BOUND`, `EXIT_CARRY_S`).  `tools/madd_prelude_check.ml`
 * holds the word/memory lemmas (`SUM_RECOVER`, `SUBBLOCK_*`) that need the
 * benchmark prelude.  Neither script is embedded in Rust: the emitter parses
 * these scripts, computes the dependency closure of an explicit root set, and
 * inlines the selected blocks verbatim (deterministic, byte-stable).
 *
 * Reused (re-stated, re-proved here so the receipt is reproducible from the
 * tree) from the XCII.151 session (`.bench/xcii151/algebra-run.log`, which is
 * git-ignored): LEVEL2G, PROD2, BIGPROD, TRUNCCONG.  REINDEX/LEVELF/TRUNCEQ are
 * not needed by these statements: the diagonal regrouping is done directly by
 * LEVEL2G plus NSUM_LMUL.  CARRY is subsumed by CARRY_TERM.
 *
 * Run (existing stamped kernel; no rebuild):
 *
 *   cat tools/mul_forms_check.ml | .bench/hol-light-stamp3/hol.sh
 *)

(* ------------------------------------------------------------------------- *)
(* lowdigits, from its prelude equation.                                     *)
(* ------------------------------------------------------------------------- *)

let lowdigits = new_definition
  `lowdigits n i = n MOD (2 EXP (64 * i))`;;

(* ------------------------------------------------------------------------- *)
(* Reused XCII.151 machinery: diagonal grouping and product expansion.        *)
(* ------------------------------------------------------------------------- *)

(* Reindex the inner diagonal sum onto the truncated product set.             *)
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

(* Partition a sum over the truncated product set by the diagonal i+j.        *)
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

(* Reindex the positional sum onto the truncated product set (XCII.151).     *)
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

(* Uncurry a nested sum into a sum over the product set.                      *)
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

(* Expand the product of two weighted limb strings into the double sum.       *)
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

(* Deliver the product sum under the truncation premise `m + n <= p`.         *)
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

(* Reduce a sum modulo B^p termwise, for a pair-indexed function atom.        *)
let MOD_NSUM_MOD_PAIR = prove
 (`!s (ff:num#num->num) n.
     FINITE s ==>
     (nsum s ff) MOD n = nsum s (\x. ff x MOD n) MOD n`,
  REPEAT GEN_TAC THEN MATCH_ACCEPT_TAC (SPEC_ALL MOD_NSUM_MOD));;

(* An off-truncation term is a multiple of B^p, hence 0 modulo B^p.           *)
let TRUNC_TERM_ZERO = prove
 (`!i j p v. p <= i + j ==>
    (2 EXP (64 * (i + j)) * v) MOD (2 EXP (64 * p)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  FIRST_X_ASSUM (MP_TAC o REWRITE_RULE[LE_EXISTS]) THEN
  DISCH_THEN (X_CHOOSE_TAC `q:num`) THEN
  POP_ASSUM SUBST1_TAC THEN
  SUBGOAL_THEN `64 * (p + q) = 64 * p + 64 * q`
   (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[LEFT_ADD_DISTRIB];
    REWRITE_TAC[EXP_ADD; GSYM MULT_ASSOC; MOD_MULT]]);;

(* Split a modular convolution sum into its truncated part.                    *)
let TRUNC_SPLIT = prove
 (`!m n p (ff:num#num->num).
     (!i j. i < m /\ j < n /\ ~(i + j < p) ==>
            ff (i,j) MOD (2 EXP (64 * p)) = 0)
     ==> (nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
         (nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p)))
    MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p))) MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p))) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p)))`
   (fun th -> REWRITE_TAC[th]) THEN
  MATCH_MP_TAC NSUM_SUPERSET THEN
  REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ONCE_REWRITE_TAC[IMP_CONJ] THEN SIMP_TAC[] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  FIRST_X_ASSUM (fun th -> MATCH_MP_TAC (SPECL [`i:num`; `j:num`] th)) THEN
  ASM_REWRITE_TAC[NOT_LT]);;

(* The full and truncated product sums agree modulo B^p.                      *)
let TRUNCCONG = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {i,j | i < m /\ j < n}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p)) =
     nsum {i,j | i < m /\ j < n /\ i + j < p}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC (SPEC_ALL TRUNC_SPLIT) THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  MATCH_MP_TAC (SPECL [`i:num`; `j:num`; `p:num`; `(dA i) * (dB j)`]
                 TRUNC_TERM_ZERO) THEN
  ASM_REWRITE_TAC[]);;

(* Recover the carried high word from the division identity (XCII.156).      *)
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

(* Drop the zero high word after the carry has been recovered.               *)
let CARRY_LAST = prove
 (`!N a b c mem h l:num.
     h = 0 /\ N * (2 EXP 64 * h + l) + mem = c + a * b
     ==> N * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `N * (2 EXP 64 * h + l) + mem = c + a * b` THEN
  UNDISCH_TAC `h = 0` THEN DISCH_THEN SUBST1_TAC THEN
  SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; ARITH_RULE `c + a * b:num = a * b + c`]);;

(* The terminal carry as the quotient of the pair sum (XCII.156).            *)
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

(* ------------------------------------------------------------------------- *)
(* T11.27.2  Uniform three-word accumulator bound.                            *)
(*                                                                            *)
(* B = 2^64.  With C <= B^2-1, z <= B-1, N <= B-1:                           *)
(*   C + z + N*(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3.                          *)
(* No m+n<=p premise; the bound is a pure arithmetic fact about the window.   *)
(* ------------------------------------------------------------------------- *)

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

(* ------------------------------------------------------------------------- *)
(* Transitional lemma: the diagonal grouping of the truncated convolution.    *)
(* ------------------------------------------------------------------------- *)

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

(* Monotonicity of `2 EXP` (XCII.157).                                       *)
let EXP2_LE = prove
 (`!A B:num. A <= B ==> 2 EXP A <= 2 EXP B`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LE_EXP] THEN
  COND_CASES_TAC THENL
   [POP_ASSUM MP_TAC THEN ARITH_TAC;
    DISJ2_TAC THEN ASM_REWRITE_TAC[]]);;

(* The product of two bounded operands fits the destination (XCII.157).      *)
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

(* Conjoin a recovered division identity with the stored low word (XCII.156). *)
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

(* ------------------------------------------------------------------------- *)
(* Report: zero hypotheses and the standard mask for every theorem.           *)
(* Statement digest: the project convention (tools/w1_hol_capture.ml).        *)
(* ------------------------------------------------------------------------- *)

let canon s =
  let b = Buffer.create (String.length s) in
  let sp = ref true in
  String.iter
    (fun c ->
      if c = ' ' || c = '\n' || c = '\t' || c = '\r' then
        (if not !sp then Buffer.add_char b ' '; sp := true)
      else (Buffer.add_char b c; sp := false))
    s;
  Buffer.contents b;;

let sha256_hex (message : string) =
  let k = [|
    0x428a2f98l; 0x71374491l; 0xb5c0fbcfl; 0xe9b5dba5l;
    0x3956c25bl; 0x59f111f1l; 0x923f82a4l; 0xab1c5ed5l;
    0xd807aa98l; 0x12835b01l; 0x243185bel; 0x550c7dc3l;
    0x72be5d74l; 0x80deb1fel; 0x9bdc06a7l; 0xc19bf174l;
    0xe49b69c1l; 0xefbe4786l; 0x0fc19dc6l; 0x240ca1ccl;
    0x2de92c6fl; 0x4a7484aal; 0x5cb0a9dcl; 0x76f988dal;
    0x983e5152l; 0xa831c66dl; 0xb00327c8l; 0xbf597fc7l;
    0xc6e00bf3l; 0xd5a79147l; 0x06ca6351l; 0x14292967l;
    0x27b70a85l; 0x2e1b2138l; 0x4d2c6dfcl; 0x53380d13l;
    0x650a7354l; 0x766a0abbl; 0x81c2c92el; 0x92722c85l;
    0xa2bfe8a1l; 0xa81a664bl; 0xc24b8b70l; 0xc76c51a3l;
    0xd192e819l; 0xd6990624l; 0xf40e3585l; 0x106aa070l;
    0x19a4c116l; 0x1e376c08l; 0x2748774cl; 0x34b0bcb5l;
    0x391c0cb3l; 0x4ed8aa4al; 0x5b9cca4fl; 0x682e6ff3l;
    0x748f82eel; 0x78a5636fl; 0x84c87814l; 0x8cc70208l;
    0x90befffal; 0xa4506cebl; 0xbef9a3f7l; 0xc67178f2l |] in
  let rotr x n =
    Int32.logor (Int32.shift_right_logical x n) (Int32.shift_left x (32 - n)) in
  let get32 s i =
    let b j = Int32.of_int (Char.code s.[i + j]) in
    Int32.logor (Int32.shift_left (b 0) 24)
      (Int32.logor (Int32.shift_left (b 1) 16)
        (Int32.logor (Int32.shift_left (b 2) 8) (b 3))) in
  let len = String.length message in
  let padded = Buffer.create (len + 72) in
  Buffer.add_string padded message;
  Buffer.add_char padded '\x80';
  let pad = if len mod 64 < 56 then 56 - len mod 64 else 120 - len mod 64 in
  for _ = 1 to pad - 1 do Buffer.add_char padded '\x00' done;
  let bitlen = Int64.mul (Int64.of_int len) 8L in
  for i = 7 downto 0 do
    Buffer.add_char padded
      (Char.chr
         (Int64.to_int
            (Int64.logand (Int64.shift_right_logical bitlen (8 * i)) 0xffL)))
  done;
  let data = Buffer.contents padded in
  let h0 = ref 0x6a09e667l and h1 = ref 0xbb67ae85l
  and h2 = ref 0x3c6ef372l and h3 = ref 0xa54ff53al
  and h4 = ref 0x510e527fl and h5 = ref 0x9b05688cl
  and h6 = ref 0x1f83d9abl and h7 = ref 0x5be0cd19l in
  let w = Array.make 64 0l in
  let blocks = String.length data / 64 in
  for block = 0 to blocks - 1 do
    let base = block * 64 in
    for i = 0 to 15 do w.(i) <- get32 data (base + (i * 4)) done;
    for i = 16 to 63 do
      let s0 = Int32.logxor (rotr w.(i - 15) 7)
                 (Int32.logxor (rotr w.(i - 15) 18)
                    (Int32.shift_right_logical w.(i - 15) 3)) in
      let s1 = Int32.logxor (rotr w.(i - 2) 17)
                 (Int32.logxor (rotr w.(i - 2) 19)
                    (Int32.shift_right_logical w.(i - 2) 10)) in
      w.(i) <- Int32.add (Int32.add w.(i - 16) s0) (Int32.add w.(i - 7) s1)
    done;
    let a = ref !h0 and b = ref !h1 and c = ref !h2 and d = ref !h3
    and e = ref !h4 and f = ref !h5 and g = ref !h6 and h = ref !h7 in
    for i = 0 to 63 do
      let s1 = Int32.logxor (rotr !e 6)
                 (Int32.logxor (rotr !e 11) (rotr !e 25)) in
      let ch = Int32.logxor (Int32.logand !e !f)
                 (Int32.logand (Int32.lognot !e) !g) in
      let t1 = Int32.add (Int32.add (Int32.add !h s1)
                            (Int32.add ch k.(i))) w.(i) in
      let s0 = Int32.logxor (rotr !a 2)
                 (Int32.logxor (rotr !a 13) (rotr !a 22)) in
      let maj = Int32.logxor (Int32.logand !a !b)
                  (Int32.logxor (Int32.logand !a !c) (Int32.logand !b !c)) in
      let t2 = Int32.add s0 maj in
      h := !g; g := !f; f := !e;
      e := Int32.add !d t1;
      d := !c; c := !b; b := !a;
      a := Int32.add t1 t2
    done;
    h0 := Int32.add !h0 !a; h1 := Int32.add !h1 !b;
    h2 := Int32.add !h2 !c; h3 := Int32.add !h3 !d;
    h4 := Int32.add !h4 !e; h5 := Int32.add !h5 !f;
    h6 := Int32.add !h6 !g; h7 := Int32.add !h7 !h
  done;
  String.concat ""
    (List.map (fun x -> Printf.sprintf "%08lx" x)
       [!h0; !h1; !h2; !h3; !h4; !h5; !h6; !h7]);;

(* ------------------------------------------------------------------------- *)
(* T11.30.6  Conditional subtraction and the decoded branch.                  *)
(*                                                                            *)
(* `U = MIN (k+1) m`, `L = (k+1)-n` (natural subtraction is already `max 0`).  *)
(* The machine's `subs` computes `U - L` in nat; `b.ls` is taken exactly when  *)
(* `U <= L`, i.e. when the result is zero.  This is the wrap case `U < L`: the *)
(* natural result is 0 and the branch is taken, but the counter is NOT claimed *)
(* to equal `N` there -- only the empty/positive dichotomy is.  The rule is    *)
(* general in `k m n`; it is not a `madd` instance.                           *)
(* ------------------------------------------------------------------------- *)

let COND_SUB_BRANCH = prove
 (`!U L:num.
     ((U - L = 0) <=> U <= L) /\
     (U <= L ==> U - L = 0) /\
     (L < U ==> 0 < U - L)`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let COND_SUB_MINMAX = prove
 (`!k m n:num.
     (((MIN (k + 1) m) - ((k + 1) - n) = 0) <=>
      (MIN (k + 1) m) <= ((k + 1) - n)) /\
     ((MIN (k + 1) m) <= ((k + 1) - n) ==>
      (MIN (k + 1) m) - ((k + 1) - n) = 0) /\
     (((k + 1) - n) < (MIN (k + 1) m) ==>
      0 < (MIN (k + 1) m) - ((k + 1) - n))`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (ISPECL [`MIN (k + 1) m:num`; `(k + 1) - n:num`] COND_SUB_BRANCH));;

(* ------------------------------------------------------------------------- *)
(* T11.30.7  The one-term partial-sum extension.                              *)
(*                                                                            *)
(* Core `NSUM_CLAUSES_NUMSEG_LT` read as an append: extending the prefix      *)
(* `{k | k < n}` by the single new index `n`.  The inner body's partial sum    *)
(* grows by exactly one operand product; this is the summand extension, not a  *)
(* `madd` instance.                                                           *)
(* ------------------------------------------------------------------------- *)

let NSUM_APPEND_ONE = prove
 (`!f:num->num n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n`,
  REPEAT GEN_TAC THEN REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]);;

(* ------------------------------------------------------------------------- *)
(* T11.30.8  Generic nested conservation.                                     *)
(*                                                                            *)
(* An outer invariant `Z + B^i*C = c + S` with carried value `C`, and an inner *)
(* accumulator `A = C + Zi + D` (`Zi` the destination limb the pass reads, `D` *)
(* the pass contribution).  The epilogue stores the low word (`A MOD B`) into  *)
(* the limb and carries `A DIV B`, i.e. rewrites the limb `Zi` to `znew` with  *)
(* `A = B*C' + znew`, `Z = B^i*Zi + rest`.  Then the outer invariant advances   *)
(* with the weighted contribution `B^i*D`.  This is a pure `num` rule about    *)
(* any radix `B`, index `i`, and decomposition; it names no routine.           *)
(* ------------------------------------------------------------------------- *)

let CONSERV_STORE_FACTOR = prove
 (`!B C C' Zi znew rest D i:num.
     B*C' + znew = C + Zi + D
     ==> B EXP i * (B*C') + (B EXP i*znew + rest) = B EXP i*(C+Zi+D)+rest`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN
    REWRITE_TAC[h] THEN REWRITE_TAC[ADD_ASSOC]));;

let CONSERV_CARRY_EXPAND = prove
 (`!B C Zi rest D c S i:num.
     B EXP i*C + (B EXP i*Zi + rest) = c + S
     ==> B EXP i*(C+Zi+D)+rest = c+(S+B EXP i*D)`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN SUBST1_TAC (GSYM h) THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; ADD_ASSOC] THEN
    ABBREV_TAC `x = B EXP i * C` THEN ABBREV_TAC `y = B EXP i * Zi` THEN
    ABBREV_TAC `z = B EXP i * D` THEN ARITH_TAC));;

let NESTED_CONSERVATION = prove
 (`!A B C C' c S D Zi znew rest i:num.
     A = C + Zi + D /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) =
         c + (S + B EXP i * D)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `B * C' + znew = C + Zi + D` ASSUME_TAC THENL
   [ASM_MESON_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `B EXP (i + 1) = B EXP i * B` SUBST1_TAC THENL
   [REWRITE_TAC[EXP_ADD; EXP_1]; ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `B EXP i * (C + Zi + D) + rest` THEN CONJ_TAC THENL
   [REWRITE_TAC[GSYM MULT_ASSOC] THEN
    MATCH_MP_TAC CONSERV_STORE_FACTOR THEN ASM_MESON_TAC[];
    MATCH_MP_TAC CONSERV_CARRY_EXPAND THEN ASM_MESON_TAC[]]);;

(* ------------------------------------------------------------------------- *)
(* T11.30.9  Zero-trip is the same conservation with `D = 0`.                 *)
(* ------------------------------------------------------------------------- *)

let CONSERV_ZERO = prove
 (`!A B C C' c S Zi znew rest i:num.
     A = C + Zi /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) = c + S`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `c + (S + B EXP i * (0:num))` THEN CONJ_TAC THENL
   [MATCH_MP_TAC (ISPECL
      [`A:num`; `B:num`; `C:num`; `C':num`; `c:num`; `S:num`; `0:num`;
       `Zi:num`; `znew:num`; `rest:num`; `i:num`] NESTED_CONSERVATION) THEN
    ASM_MESON_TAC[ADD_CLAUSES; MULT_CLAUSES];
    REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]]);;

(* ------------------------------------------------------------------------- *)
(* Report: zero hypotheses and the standard mask for every theorem.           *)
(* ------------------------------------------------------------------------- *)

let mul_form_theorems = [
  ("LEVELF", LEVELF);
  ("LEVEL2G", LEVEL2G);
  ("REINDEX", REINDEX);
  ("PROD2", PROD2);
  ("BIGPROD", BIGPROD);
  ("TRUNCEQ", TRUNCEQ);
  ("MOD_NSUM_MOD_PAIR", MOD_NSUM_MOD_PAIR);
  ("TRUNC_TERM_ZERO", TRUNC_TERM_ZERO);
  ("TRUNC_SPLIT", TRUNC_SPLIT);
  ("TRUNCCONG", TRUNCCONG);
  ("CARRY", CARRY);
  ("CARRY_LAST", CARRY_LAST);
  ("EXIT_CARRY", EXIT_CARRY);
  ("ACC_BOUND_3WORD", ACC_BOUND_3WORD);
  ("DIAG_TRUNC", DIAG_TRUNC);
  ("CONV_TRUNC", CONV_TRUNC);
  ("CONV_TRUNC_ADD", CONV_TRUNC_ADD);
  ("CARRY_TERM", CARRY_TERM);
  ("BRIDGE_POS", BRIDGE_POS);
  ("EXP2_LE", EXP2_LE);
  ("PROD_BOUND", PROD_BOUND);
  ("EXIT_CARRY_S", EXIT_CARRY_S);
  ("CONJ1", CONJ1);
  ("COND_SUB_BRANCH", COND_SUB_BRANCH);
  ("COND_SUB_MINMAX", COND_SUB_MINMAX);
  ("NSUM_APPEND_ONE", NSUM_APPEND_ONE);
  ("CONSERV_STORE_FACTOR", CONSERV_STORE_FACTOR);
  ("CONSERV_CARRY_EXPAND", CONSERV_CARRY_EXPAND);
  ("NESTED_CONSERVATION", NESTED_CONSERVATION);
  ("CONSERV_ZERO", CONSERV_ZERO);
];;

List.iter (fun (name, th) ->
  let statement = canon (string_of_term (concl th)) in
  Printf.printf "%s hyps=%d mask=[%s] sha256=%s statement=%s\n%!"
    name (List.length (hyp th))
    (String.concat "," (List.map string_of_int (stamp_of th)))
    (sha256_hex statement) statement)
  mul_form_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) mul_form_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) mul_form_theorems
      then Printf.printf "===MUL_FORMS_OK===\n%!"
      else failwith "MUL_FORMS: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "MUL_FORMS: a theorem retained hypotheses";;
