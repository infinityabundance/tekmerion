(* tools/madd_bridge_x86_check.ml -- the x86-state overflow channel and the
 * `bigdigit` -> `val` bridge for the emitted `madd` library (T11.66.9).
 *
 * These are GENERAL lemmas.  Nothing below names a routine, a register list, a
 * task id or a step count:
 *
 *   c4                  the fourth word of the decoded three-word accumulator
 *                       window at product position `t`, taken at the maximal
 *                       admissible contents of its words.  It is a function of
 *                       the accumulator word roles, not a `madd` constant; a
 *                       proof whose channel is `c4` obtains `c4 t = 0` from the
 *                       shared three-word bound `ACC_BOUND_3WORD`.
 *   C4_PREFIX_INDEX     the fourth word is zero on every pass position.
 *   C4_OVERFLOW_ZERO_X86
 *                       the radix-weighted double sum over all passes is zero.
 *   BIGDIGIT_BYTES64_VAL
 *                       a limb read of a stored bignum is the `val` of the
 *                       corresponding `bytes64` window.
 *   MADD_BIGDIGIT_SUM_READ
 *                       the same bridge under both triangular `nsum`s (nested
 *                       `NSUM_EQ`), with the limb bounds and product order
 *                       closed.
 *
 * The reference proofs are the ones already proved in the captured harness
 * (`tools/x86_madd_exit.capture.ml`, "read, do not edit").  They are moved
 * here verbatim so the emitter can inline them; the emitter appends this file
 * only to an `x86state` answer (the bridge lemmas are monomorphic in the state
 * because `read`/`memory` are).  The ARM answer therefore keeps its script and
 * its bytes.
 *
 * `c4` is declared here rather than in the pure-`num` core script because it is
 * only meaningful for the word-role accumulator; the core script's only
 * definitions (`lowdigits`) are deliberately excluded from the answer, whose
 * prelude already binds them.
 *
 * Replay with the genuine x86 prelude, e.g. via
 * `tools/x86_madd_exit.capture.ml`'s environment.  Every lemma is `hyps=0`
 * with the standard axiom mask `[1;2;3]`.
 *)

(* T11.65.6b -- the overflow channel, as a function of the decoded word roles. *)
let c4 = new_definition
 (`c4 = \t:num.
      ((2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (t + 1) * (2 EXP 64 - 1) EXP 2) DIV (2 EXP 192)`);;

(* T11.65.6b -- discharge the `c4` prefix from the definition + range bound.
 * At any product position `t` inside a pass (`t < N_r`, with
 * `N_r = (MIN (r+1) m) - ((r+1) - n)`), the fourth word is zero.  The window
 * is `C + z + (t+1)*(2^64-1)^2` with `C = 2^128-1`, `z = 2^64-1`, and
 * `t+1 <= N_r <= m < 2^64`, so `ACC_BOUND_3WORD` gives it `< 2^192`; `c4 t`
 * is that window divided by `2^192`, hence 0 (`DIV_LT`). *)
let C4_PREFIX_INDEX = prove
 (`!m n r t. m < 2 EXP 64 /\
             t < (MIN (r + 1) m) - ((r + 1) - n)
             ==> c4 t = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[c4] THEN
  MATCH_MP_TAC DIV_LT THEN
  MATCH_MP_TAC (GEN_ALL (MATCH_MP (TAUT `(p ==> q /\ r) ==> (p ==> r)`)
                                  (SPEC_ALL ACC_BOUND_3WORD))) THEN
  REPEAT CONJ_TAC THENL
   [ ARITH_TAC ;
     ARITH_TAC ;
     SUBGOAL_THEN `MIN (r + 1) m <= m` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(MIN (r + 1) m) - ((r + 1) - n) <= m` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_ARITH_TAC ]);;

(* The weighted double sum over all passes vanishes, from `C4_PREFIX_INDEX`. *)
let C4_OVERFLOW_ZERO_X86 = prove
 (`!m n p. m < 2 EXP 64
      ==> 2 EXP (3 * 64) *
          nsum {r | r < p} (\r. 2 EXP (64 * r) *
            nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `nsum {r | r < p} (\r. 2 EXP (64 * r) *
        nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`
   (fun th -> REWRITE_TAC[th]) THENL
   [ MATCH_MP_TAC NSUM_EQ_0 THEN
     X_GEN_TAC `rr:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
     SUBGOAL_THEN
      `nsum {k:num | k < (MIN (rr + 1) m) - ((rr + 1) - n)} (\k. c4 k) = 0`
      SUBST1_TAC THENL
      [ MATCH_MP_TAC NSUM_EQ_0 THEN
        X_GEN_TAC `kk:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
        MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `rr:num`; `kk:num`] C4_PREFIX_INDEX) THEN
        ASM_REWRITE_TAC[] ;
        REWRITE_TAC[MULT_CLAUSES] ] ;
     REWRITE_TAC[MULT_CLAUSES] ]);;

(* T11.65.6d -- the `bigdigit`/`val` bridge.  `BIGDIGIT_BIGNUM_FROM_MEMORY`
 * (the approved library fact, not a new axiom) reads the `u`-th limb of a
 * stored bignum as the `val` of the `bytes64` window at its offset.  Under the
 * operand frame this turns `bigdigit v u` into exactly the `val` read the
 * `CONJ1` diagonal uses, for `u` inside the operand length. *)
let BIGDIGIT_BYTES64_VAL = prove
 (`!base:int64 len (v:num) (s:x86state) u.
      read (memory :> bytes (base,8 * len)) s = v /\ u < len
      ==> bigdigit v u =
          val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `v = bignum_from_memory(base,len) (s:x86state)` SUBST1_TAC THENL
   [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_SIMP_TAC[]);;

(* The same bridge summed over the whole triangular invariant: the
 * `bigdigit b(...) * bigdigit a(...)` sum equals the `val`-read sum.  Proved
 * by nested `NSUM_EQ` from `BIGDIGIT_BYTES64_VAL` and the two operand
 * frames. *)
let MADD_BIGDIGIT_SUM_READ = prove
 (`!m n p (a:num) (b:num) (baseX:int64) (baseY:int64) (s:x86state).
     read (memory :> bytes (baseX,8 * m)) s = a /\
     read (memory :> bytes (baseY,8 * n)) s = b
     ==> nsum {r101 | r101 < p}
           (\r101. 2 EXP (64 * r101) *
                nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
                     (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) *
                           bigdigit a ((r101 + 1) - n + k1)))
         = nsum {x9 | x9 < p}
           (\x9. 2 EXP (64 * x9) *
                nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
                     (\k1.
                        val (read (memory :> bytes64
                             (word_add baseX (word (8 * ((x9 + 1) - n + k1))))) s) *
                        val (read (memory :> bytes64
                             (word_add baseY (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s)))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `r:num` THEN
  REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN AP_TERM_TAC THEN
  MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `k:num` THEN
  REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN
  SUBGOAL_THEN `(r + 1) - n + k < m` ASSUME_TAC THENL
   [ SUBGOAL_THEN `MIN (r + 1) m <= m` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     UNDISCH_TAC `k < MIN (r + 1) m - ((r + 1) - n)` THEN
     UNDISCH_TAC `MIN (r + 1) m <= m` THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `r - ((r + 1) - n + k) < n` ASSUME_TAC THENL
   [ SUBGOAL_THEN `MIN (r + 1) m <= r + 1` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     UNDISCH_TAC `k < MIN (r + 1) m - ((r + 1) - n)` THEN
     UNDISCH_TAC `MIN (r + 1) m <= r + 1` THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bigdigit b (r - ((r + 1) - n + k)) =
    val (read (memory :> bytes64
          (word_add baseY (word (8 * (r - ((r + 1) - n + k)))))) s)`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`baseY:int64`; `n:num`; `b:num`; `s:x86state`;
                            `r - ((r + 1) - n + k):num`] BIGDIGIT_BYTES64_VAL) THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bigdigit a ((r + 1) - n + k) =
    val (read (memory :> bytes64
          (word_add baseX (word (8 * ((r + 1) - n + k))))) s)`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`baseX:int64`; `m:num`; `a:num`; `s:x86state`;
                            `(r + 1) - n + k:num`] BIGDIGIT_BYTES64_VAL) THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  CONV_TAC NUM_RING);;
