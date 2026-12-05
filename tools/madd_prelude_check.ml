(* tools/madd_prelude_check.ml -- the word/memory half of the canonical `madd`
 * library (XCII.164 / T11.30.5).
 *
 * These four lemmas speak about the benchmark's memory model (`read`,
 * `memory`, `bytes64`, `contained`, `nonoverlapping`, `bignum_from_memory`).
 * They are therefore NOT provable against the plain stamped kernel, which
 * preloads no word/memory/ARM library (verified: `contained`, `read`,
 * `bignum_from_memory` are all undefined there; only `nsum` resolves).  They
 * are canonical here all the same: the emitter reads this file, selects the
 * dependency closure of its root set, and inlines the blocks verbatim into the
 * `madd` answer, where the benchmark prelude supplies those constants.  The
 * proof terms are the ones proved in that prelude by XCII.160 (receipt
 * `research/receipts/xcii160-madd-stitch.md`: every lemma `hyps=0`,
 * `mask=[1,2,3]`).
 *
 * To replay them, cat this file after the genuine word/memory prelude (the
 * same environment `tools/capture_emitted.sh` builds); it is intentionally
 * not run by `tools/check_kernel_library.sh` against the plain stamp.
 *)

(* The positional sum over a stored bignum recovers the operand value.        *)
let SUM_RECOVER = prove
 (`!ptr (d:num->num) k v (s:armstate).
     (\u:num. val (read (memory :> bytes64 (word_add ptr (word (8 * u)))) s)) = d /\
     read (memory :> bytes (ptr,8 * k)) s = v
     ==> nsum {i | i < k} (\i. 2 EXP (64 * i) * d i) = v`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) (SUBST1_TAC o SYM)) THEN
  REWRITE_TAC[BETA_THM] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY; BETA_THM]);;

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

(* T11.30.10: the same containment for an arbitrary base and stride -- the
   region `[base+8*k, base+8*k+8)` is contained in `[base, base+8*p)` for any
   `k < p`.  This is the general memory-region reasoning the store's
   non-modification condition needs; `SUBBLOCK_CONTAINED` is its `base = z`
   specialization. *)
let REGION_SUBBLOCK_CONTAINED = prove
 (`!base:num p k:num.
     k < p
     ==> contained (word_add (word base) (word (8 * k)),8) (word base,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * k + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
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

(* T11.30.6 (machine form).  The decoded `subs x10, x10, #1` from an in-range
   `a` with `b <= a` computes `word_sub (word a) (word b) = word (a - b)`.
   Instantiating `b = 1` gives the inner body's counter decrement `word (i+1)`
   to `word i`; the zero flag is then `i = 0` by `VAL_WORD` and `i < 2 EXP 64`.
   The branch half (`b.ls` taken iff the result is zero) is the pure
   `COND_SUB_BRANCH`/`COND_SUB_MINMAX` in the core script, not restated here. *)
let WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]]);;
