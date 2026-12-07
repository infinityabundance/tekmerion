(* tools/madd_prelude_x86_check.ml -- the x86-state mirror of the word/memory
 * half of the canonical `madd` library (XCII.339 / T11.53.2).
 *
 * Byte-for-byte identical to `tools/madd_prelude_check.ml` except that the five
 * lemmas that bind a state (`SUM_RECOVER`, `SUBS_LS_STATE`,
 * `BIGNUM_FROM_MEMORY_UPDATE_64`, `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`,
 * `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`) bind it as `x86state` rather than
 * `armstate`.  The lemmas use the state only as the carrier for memory reads
 * and writes, so the proofs are otherwise unchanged.  The emitter selects this
 * file when the composed `madd` answer is over `x86state`; the ARM answer keeps
 * `tools/madd_prelude_check.ml` and is therefore byte-identical.  Originally:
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
 (`!ptr (d:num->num) k v (s:x86state).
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

(* T11.32.3 -- the machine-semantic branch bridge.  The decoded `b.ls` is
   taken exactly when `~CF \/ ZF`; it must be related to the *word* bounds
   `val u <= val l`, not to the natural subtraction `U - L` (`3 - 5 = 0` in
   `num`, while the machine computes `2^64 - 2`; see `SUBS_WRAP_NOT_NATURAL`).
   `CF` on an ARM `subs` is the no-borrow flag, i.e. `val l <= val u`, and
   `ZF` is `word_sub u l = word 0`, i.e. `u = l`.  Their disjunction is
   therefore exactly `val u <= val l`. *)
let SUBS_LS_BRIDGE = prove
 (`!u l:int64.
     val u <= val l <=> (~(val l <= val u) \/ word_sub u l = word 0)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `((word_sub (u:int64) l = word 0) <=> (val u = val l))`
    (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[WORD_SUB_EQ_0] THEN MESON_TAC[VAL_EQ]; ALL_TAC] THEN
  ARITH_TAC);;

(* The state-reading form: given the two flags the `subs` step writes, the
   `b.ls` condition `~CF \/ ZF` is the numeric comparison of the operands. *)
let SUBS_LS_STATE = prove
 (`!u l:int64 (s:x86state).
     (read CF s <=> val l <= val u) /\
     (read ZF s <=> word_sub u l = word 0)
     ==> ((~read CF s \/ read ZF s) <=> val u <= val l)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  MATCH_ACCEPT_TAC (GSYM SUBS_LS_BRIDGE));;

(* The counterexample the bridge is stated over: the machine decrement is
   modular, not the saturating natural subtraction (`3 - 5 = 0` in `num`). *)
let SUBS_WRAP_NOT_NATURAL = prove
 (`~(word_sub (word 3:int64) (word 5) = word 0)`,
  REWRITE_TAC[WORD_SUB_EQ_0; GSYM VAL_EQ; VAL_WORD; DIMINDEX_64] THEN
  SUBGOAL_THEN `3 MOD 2 EXP 64 = 3` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `5 MOD 2 EXP 64 = 5` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  ARITH_TAC);;

(* T11.34.1 (XCII.170).  The reusable memory-update rule: storing one 64-bit
   limb at index `i < p` leaves the positional decomposition intact.  The
   pre-store sum splits (via `NSUM_DELETE`) into the `i`-th term and the rest;
   the store rewrites the `i`-th term (`READ_WRITE_VALID_COMPONENT`) and leaves
   every other limb untouched because the stored word is non-overlapping with
   it (`ORTHOGONAL_COMPONENTS_BYTES` + the memory lift).  The hypothesis
   `Z = B^i*z_i + R` is exactly the pre-store decomposition the outer
   invariant yields; the conclusion is the post-store `Z' = B^i*znew + R` the
   exit's `NESTED_CONSERVATION` step needs. *)
let BIGNUM_FROM_MEMORY_UPDATE_64 = prove
 (`!base:int64 p i znew:num (s:x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      bignum_from_memory(base,p) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> bignum_from_memory(base,p)
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  ABBREV_TAC `st = write (memory :> bytes64 (word_add base (word (8 * i))))
                         (word znew) s` THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) st)` THEN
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
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN EXPAND_TAC "st" THEN REWRITE_TAC[] THEN
    SUBGOAL_THEN `read (memory :> bytes64 (word_add base (word (8 * i))))
        (write (memory :> bytes64 (word_add base (word (8 * i))))
               (word znew) s) = word znew` SUBST1_TAC THENL
     [MATCH_MP_TAC READ_WRITE_VALID_COMPONENT THEN
      CONV_TAC VALID_COMPONENT_CONV;
      ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN EXPAND_TAC "st" THEN
    REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    SUBGOAL_THEN `orthogonal_components
        (memory :> bytes64 (word_add base (word (8 * i))))
        (memory :> bytes64 (word_add base (word (8 * j))))`
      ASSUME_TAC THENL
     [MATCH_MP_TAC ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT THEN
      CONJ_TAC THENL [CONV_TAC VALID_COMPONENT_CONV; ALL_TAC] THEN
      REWRITE_TAC[bytes64] THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_LEFT THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_RIGHT THEN
      REWRITE_TAC[ORTHOGONAL_COMPONENTS_BYTES] THEN
      SUBGOAL_THEN `nonoverlapping ((word_add base (word (8 * i))):int64,8)
                                   ((word_add base (word (8 * j))):int64,8)`
        (MP_TAC o REWRITE_RULE[nonoverlapping]) THENL
       [FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
        DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
        DISCH_TAC THEN ASM_REWRITE_TAC[]];
       ALL_TAC] THEN
    MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
    ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R`
    MP_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN
    EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
     [REMOVE_THEN "D1" (fun th -> REWRITE_TAC[GSYM th]);
      REMOVE_THEN "H1" ACCEPT_TAC];
    REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]]);;

(* T11.34.1 (XCII.171).  The within-array non-overlap and the whole-array
   store frame.  `WITHIN_ARRAY_NONOVERLAPPING` derives the pointwise
   non-overlap of two distinct limbs from `8 * p < 2 EXP 64` (the bound the
   destination array fits in the 64-bit address space without wrapping),
   using the prelude's own offset rule `NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH`;
   the wrapper is the exact hypothesis shape of the update rule.
   `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64` is the store frame in whole-array
   `read (bytes(base,8*p))` form: it instantiates `BIGNUM_FROM_MEMORY_UPDATE_64`
   (`bignum_from_memory` <-> `read (bytes ...)` via `BIGNUM_FROM_MEMORY_BYTES`)
   so the post-store array read is `B^i*znew + R`.  All three hyps=0,
   mask=[1,2,3] (capture: research/receipts/xcii171-store-frame.md). *)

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

let WITHIN_ARRAY_POINTWISE = prove
 (`!base:int64 p i:num.
     8 * p < 2 EXP 64 /\ i < p
     ==> !j:num. j < p /\ ~(j = i) ==>
         nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
  ASM_REWRITE_TAC[] THEN ASM_MESON_TAC[]);;

let BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 = prove
 (`!base:int64 p i znew:num (s:x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p))
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `bignum_from_memory(base,p) s =
      2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R`
    ASSUME_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  MATCH_MP_TAC BIGNUM_FROM_MEMORY_UPDATE_64 THEN
  REPEAT CONJ_TAC THENL
   [FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC]);;

(* T11.37.1-T11.37.2 (XCII.173).  The *pointwise* destination frame.  Rather
   than unfolding a `MAYCHANGE` into nested existential writes, this takes the
   two facts the transition actually exposes -- the stored limb at the new
   state and the pointwise preservation of every other limb -- and decomposes
   the array sum directly.  With `znew` the stored value and `R` the unaffected
   positional contribution, the pre-store decomposition at `s` becomes the
   post-store decomposition at `s'`.  It is parameterised in base/length/index
   and needs no non-overlap or component orthogonality: those belong to
   whoever supplies the pointwise preservation (the simulation).  hyps=0,
   mask=[1,2,3] (capture: research/receipts/xcii173-pointwise-frame.md). *)
let BIGNUM_FROM_MEMORY_POINTWISE_FRAME = prove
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

