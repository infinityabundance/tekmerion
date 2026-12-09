(* ------------------------------------------------------------------------- *)
(* tools/bigdigit_correspondence.ml                                          *)
(*                                                                           *)
(* T11.62.3.1 -- the x86 `madd` bigdigit <-> memory correspondence, tracked.  *)
(*                                                                           *)
(* This file is the reproducible form of the scratch script that lived under  *)
(* the git-ignored `.bench/xcii364/bigdigit-correspondence/`.  It is proved    *)
(* against the genuine x86 word/memory prelude (`.bench/xcii34/gen`) by the    *)
(* runner `tools/run_bigdigit_correspondence.sh`, one capped process at a      *)
(* time.  It records:                                                          *)
(*                                                                           *)
(*   1. the two bridge orientations -- `bigdigit -> read` (the prelude's       *)
(*      BIGDIGIT_BIGNUM_FROM_MEMORY repacked) and the reverse, stepper-        *)
(*      friendly `read -> word (bigdigit)` (T11.62.3.1);                      *)
(*   2. the two source-read facts placed in the step context before stepping, *)
(*      oriented `read (...) = word (bigdigit ...)`;                          *)
(*   3. the generic window-carry lemma that discharges the range engine's      *)
(*      exact `c4 <= 0` goal without an `madd`-specific prefix.               *)
(*                                                                           *)
(* The term-size metric `x86_tsize` counts one node per Var/Const plus one     *)
(* per Comb/Abs.  The inline load is 35 nodes, the digit atom 5.               *)
(* ------------------------------------------------------------------------- *)

let rec x86_tsize tm =
  match tm with
  | Comb (t1, t2) -> 1 + x86_tsize t1 + x86_tsize t2
  | Abs (_, b) -> 1 + x86_tsize b
  | Var _ | Const _ -> 1;;

(* (1a) The prelude's conditional form repacked, frame-consuming, into the    *)
(* `bigdigit -> memory read` direction.                                      *)
let X86_BIGDIGIT_MEMORY = prove
 (`!a base k (s:x86state).
      bignum_from_memory(base,k) s = a
      ==> !u. u < k
          ==> bigdigit a u =
              val(read (memory :> bytes64(word_add base (word(8 * u)))) s)`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `bigdigit a u = bigdigit (bignum_from_memory(base,k) s) u`
    SUBST1_TAC THENL
   [ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
  COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC]);;

(* (1b) T11.62.3.1: the reverse orientation the stepper consumes.  A load is *)
(* an int64; writing it as `word (bigdigit ...)` keeps the 5-node atom        *)
(* instead of expanding to the 35-node inline read.                          *)
let READ_EQ_WORD_BIGDIGIT = prove
 (`!a base len (s:x86state) u.
      bignum_from_memory(base,len) s = a /\ u < len
      ==> read (memory :> bytes64 (word_add base (word (8 * u)))) s =
          word (bigdigit a u)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `bigdigit a u = val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)`
   SUBST1_TAC THENL
   [SUBGOAL_THEN `bigdigit a u = bigdigit (bignum_from_memory(base,len) s) u`
      SUBST1_TAC THENL
     [ASM_REWRITE_TAC[]; ALL_TAC] THEN
    REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
    COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC];
    REWRITE_TAC[WORD_VAL]]);;

(* (2) The two source operands of the inner-body transition, `x[k]` and        *)
(* `y[i-k]`, and the destination limb `z[i]` read by the exit's store.        *)
let X86_MADD_INNER_SOURCE_READS = prove
 (`!a b (x:num) (y:num) m n (s:x86state) k i.
      bignum_from_memory(word x,m) s = a /\
      bignum_from_memory(word y,n) s = b /\
      k < m /\ i - k < n
      ==> bigdigit a k =
            val(read (memory :> bytes64(word_add (word x) (word(8 * k)))) s) /\
          bigdigit b (i - k) =
            val(read (memory :> bytes64(word_add (word y) (word(8 * (i - k))))) s)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN CONJ_TAC THENL
   [SUBGOAL_THEN `bigdigit a k =
        bigdigit (bignum_from_memory(word x,m) s) k` SUBST1_TAC THENL
     [ASM_REWRITE_TAC[];
      REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
      COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC]];
    SUBGOAL_THEN `bigdigit b (i - k) =
        bigdigit (bignum_from_memory(word y,n) s) (i - k)` SUBST1_TAC THENL
     [ASM_REWRITE_TAC[];
      REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
      COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC]]]);;

let X86_MADD_INNER_DEST_READ = prove
 (`!z0 (z:num) p (s:x86state) i.
      bignum_from_memory(word z,p) s = z0 /\ i < p
      ==> bigdigit z0 i =
            val(read (memory :> bytes64(word_add (word z) (word(8 * i)))) s)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `bigdigit z0 i =
      bigdigit (bignum_from_memory(word z,p) s) i` SUBST1_TAC THENL
   [ASM_REWRITE_TAC[];
    REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
    COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC]]);;

(* The window indices of the first inner-body transition, `k = MIN(i+1) m -   *)
(* (i'+1)` and `i-k`, inside the loop's legal range.                          *)
let min_le_left = prove
 (`!a b:num. MIN a b <= a`,
  REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THENL
   [ARITH_TAC;
    MATCH_MP_TAC(ARITH_RULE `~(a <= b) ==> b <= a`) THEN ASM_REWRITE_TAC[]]);;
let min_le_right = prove
 (`!a b:num. MIN a b <= b`,
  REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THEN
  ASM_REWRITE_TAC[] THEN ARITH_TAC);;

let X_SRC_INDEX_BOUND = prove
 (`!i m n i'. i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
              ==> MIN (i + 1) m - (i' + 1) < m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_right); ALL_TAC] THEN
  SUBGOAL_THEN `0 < MIN (i + 1) m - ((i + 1) - n)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  MATCH_MP_TAC(ARITH_RULE
    `MIN (i + 1) m <= m /\
     0 < MIN (i + 1) m - ((i + 1) - n)
     ==> MIN (i + 1) m - (i' + 1) < m`) THEN
  ASM_REWRITE_TAC[]);;
let Y_SRC_INDEX_BOUND = prove
 (`!i m n i'. i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
              ==> i - (MIN (i + 1) m - (i' + 1)) < n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `MIN (i + 1) m <= i + 1` ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_left); ALL_TAC] THEN
  MATCH_MP_TAC(ARITH_RULE
    `i' + 1 <= MIN (i + 1) m - ((i + 1) - n) /\ MIN (i + 1) m <= i + 1
     ==> i - (MIN (i + 1) m - (i' + 1)) < n`) THEN
  ASM_REWRITE_TAC[]);;

(* (2b) The exact facts placed in the step context *before* stepping          *)
(* (T11.62.3.1), oriented `read (...) = word (bigdigit ...)`.  The frame in   *)
(* the obligation is the `bytes` form; the reader produces the `word` atom.   *)
let X_SRC_READ = prove
 (`!a b (x:num) (y:num) m n (s:x86state) i i'.
      read (memory :> bytes (word x,8 * m)) s = a /\
      i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
      ==> read (memory :> bytes64
                  (word_add (word x)
                     (word (8 * (MIN (i + 1) m - (i' + 1)))))) s =
          word (bigdigit a (MIN (i + 1) m - (i' + 1)))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (ISPECL
    [`a:num`; `word x:int64`; `m:num`; `s:x86state`;
     `MIN (i + 1) m - (i' + 1):num`] READ_EQ_WORD_BIGDIGIT) THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC (ISPECL
      [`i:num`; `m:num`; `n:num`; `i':num`] X_SRC_INDEX_BOUND) THEN
    ASM_REWRITE_TAC[]]);;

let Y_SRC_READ = prove
 (`!a b (x:num) (y:num) m n (s:x86state) i i'.
      read (memory :> bytes (word y,8 * n)) s = b /\
      i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
      ==> read (memory :> bytes64
                  (word_add (word y)
                     (word (8 * (i - (MIN (i + 1) m - (i' + 1))))))) s =
          word (bigdigit b (i - (MIN (i + 1) m - (i' + 1))))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (ISPECL
    [`b:num`; `word y:int64`; `n:num`; `s:x86state`;
     `i - (MIN (i + 1) m - (i' + 1)):num`] READ_EQ_WORD_BIGDIGIT) THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC (ISPECL
      [`i:num`; `m:num`; `n:num`; `i':num`] Y_SRC_INDEX_BOUND) THEN
    ASM_REWRITE_TAC[]]);;

(* (3) The per-step `c4 = 0` conjunct, closed from the range engine's exact  *)
(* goal rather than an `madd`-specific prefix (T11.62.1).  The engine         *)
(* (`x86_madd_bounds(64)`) reports, as a `RADIX_FOLD_BOUNDED` certificate:    *)
(*                                                                            *)
(*   (A = B^3*c4 + low_three_words /\ 0 <= low_three_words                    *)
(*    /\ A <= 6277101735386680763155224689365789489249393205895336296445)     *)
(*   ==> c4 <= 0                                                              *)
(*                                                                            *)
(* i.e. `A <= B^3 - 2*B^2 + 4*B - 3 < B^3` with `B = 2 EXP 64`.  The generic  *)
(* window lemma below is the kernel discharge of that goal; it names no       *)
(* madd-specific bound.                                                      *)
let CARRY_ZERO_FROM_BELOW_WINDOW = prove
 (`!A low c4.
      A = (2 EXP 64) EXP 3 * c4 + low /\ A < (2 EXP 64) EXP 3 ==> c4 = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(2 EXP 64) EXP 3 * c4 <= A` ASSUME_TAC THENL
   [ASM_REWRITE_TAC[] THEN
    MATCH_ACCEPT_TAC
      (ISPECL [`(2 EXP 64) EXP 3 * c4:num`; `low:num`] LE_ADD);
    ALL_TAC] THEN
  SUBGOAL_THEN `(2 EXP 64) EXP 3 * c4 < (2 EXP 64) EXP 3` ASSUME_TAC THENL
   [MATCH_MP_TAC LET_TRANS THEN EXISTS_TAC `A:num` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]; ALL_TAC] THEN
  ASM_CASES_TAC `c4 = 0` THEN ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `1 <= c4` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(2 EXP 64) EXP 3 * 1 <= (2 EXP 64) EXP 3 * c4`
    ASSUME_TAC THENL
   [MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL
     [REWRITE_TAC[LE_REFL]; ASM_REWRITE_TAC[]]; ALL_TAC] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[MULT_CLAUSES]) THEN
  SUBGOAL_THEN `(2 EXP 64) EXP 3 <= A` ASSUME_TAC THENL
   [MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `(2 EXP 64) EXP 3 * c4` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]; ALL_TAC] THEN
  ASM_ARITH_TAC);;

let X86_MADD_C4_ZERO_FROM_RANGE = prove
 (`!A c4 low.
      A = (2 EXP 64) EXP 3 * c4 + low /\
      0 <= low /\
      A <= 6277101735386680763155224689365789489249393205895336296445
      ==> c4 = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (ISPECL [`A:num`; `low:num`; `c4:num`]
    CARRY_ZERO_FROM_BELOW_WINDOW) THEN
  CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    MATCH_MP_TAC LET_TRANS THEN
    EXISTS_TAC `6277101735386680763155224689365789489249393205895336296445` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV]]);;

(* (4) The inner-initial `jbe` branch predicate (T11.62.3.2).  The decoded
   `sub rbx,rax; jbe` is not-taken exactly when the trip count is positive;
   once `RBP = word m` and the `val(word_add ..)` terms reduce, the compare is
   this pure-num predicate.  Proven standalone, `hyps=0`.  (Wiring it into the
   `(3.1)` step still needs `read RBP s = word m`, which the emitted outer
   invariant does not carry -- see the receipt.) *)
let INNER_TRIP_POSITIVE = prove
 (`!i m n. 0 < MIN (i + 1) m - ((i + 1) - n)
           ==> (if i + 1 < m then i + 1 else m) >
               (if i + 1 < n then 0 else (i + 1) - n)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ASM_CASES_TAC `i + 1 < m` THEN
  ASM_CASES_TAC `i + 1 < n` THEN
  ASM_SIMP_TAC[MIN; ARITH] THEN ASM_ARITH_TAC);;

let INNER_TRIP_FLAGS = prove
 (`!i m n.
      0 < MIN (i + 1) m - ((i + 1) - n)
      ==> ~((if i + 1 < m then i + 1 else m) <
            (if i + 1 < n then 0 else (i + 1) - n)) /\
          ~(((if i + 1 < m then i + 1 else m) -
             (if i + 1 < n then 0 else (i + 1) - n)) = 0)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ASM_CASES_TAC `i + 1 < m` THEN
  ASM_CASES_TAC `i + 1 < n` THEN
  ASM_SIMP_TAC[MIN; ARITH] THEN ASM_ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* Report: term sizes and the hyps/stamp of every lemma.                      *)
(* ------------------------------------------------------------------------- *)

print_string ("TSIZE_INLINE_READ=" ^ string_of_int (x86_tsize
  `val(read (memory :> bytes64(word_add (word x) (word(8 * k)))) s)`) ^ "\n");;
print_string ("TSIZE_DIGIT_READ=" ^ string_of_int (x86_tsize `bigdigit a k`) ^ "\n");;
print_string ("TSIZE_INLINE_PRODUCT=" ^ string_of_int (x86_tsize
  `(val(read (memory :> bytes64(word_add (word x) (word(8 * k)))) s)) *
   (val(read (memory :> bytes64(word_add (word y) (word(8 * (i - k))))) s))`) ^ "\n");;
print_string ("TSIZE_DIGIT_PRODUCT=" ^ string_of_int (x86_tsize
  `(bigdigit a k) * (bigdigit b (i - k))`) ^ "\n");;
print_string ("TSIZE_X_SRC_READ=" ^ string_of_int (x86_tsize (concl X_SRC_READ)) ^ "\n");;
print_string "===BIGDIGIT_CORRESPONDENCE_OK===\n";;
