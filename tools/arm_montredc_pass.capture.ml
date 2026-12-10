(* tools/arm_montredc_pass.capture.ml -- the machine-level per-pass first half
 * for the decoded ARM `bignum_montredc` region (T11.65.12, XCII.394).
 *
 * WHAT IS CHECKED HERE
 * --------------------
 * The object is the real `arm/generic/bignum_montredc.o`, defined from the ELF
 * and executed by `ARM_MK_EXEC_RULE`.  The prologue at `pc+0x80 .. pc+0x9c`
 * (the outer-pass head) is simulated for the decoded instruction sequence, so
 * the transition `s -> s1` is the machine's, not a hand-written relation.
 *
 * `MONTREDC_PROLOGUE_SIM` states and proves that decoded transition: from the
 * outer-pass head to `pc+0xa0` (the `cbz` before the inner loop).
 *
 * `MONT_ENTRY_DIV` is the general arithmetic first half: it is the decoded
 * entry cancellation with the entry carry internal.  It is proved here and in
 * `tools/conservation_check.ml` at `hyps=0`, mask `[1; 2; 3]`.
 *
 * The whole per-pass relation `B*T' = T + q*N + R*a` over the real states is
 * NOT claimed.  The exact remaining conjunct is printed as
 * `MONTREDC_REMAINING=...` and the process exits non-zero (fail-closed).
 *
 * Since the XCII.400 pass the one-limb recurrence itself is proved as the
 * general arithmetic lemma `MONT_BODY_STEP` (tools/conservation_check.ml,
 * `hyps=0`, mask [1;2;3]): from the three DIVISION decompositions of
 * `z_k+c_k+h_k`, `q*m_k` and `s1+low` it yields
 *   `s_k + B*(c2+h_{k+1}) = z_k + q*m_k + (h_k + c_k)`,
 * i.e. `s_k + B*c_{k+1} = z_k + q*m_k + c_k`.  What is still open on the
 * machine is instantiating those three decompositions from the decoded
 * `0xa4..0xc0` register/flag outputs (the `val`/`bitval` -> `MOD`/`DIV`
 * step), the store/index/branch `0xc0..0xd0`, and the induction over
 * `k = 1..n-1`, then `0xd4..0xf8` and the final reduction.
 *
 * Run (stamped image; x25_prelude_arm preloaded by the build script):
 *   (see the receipt for the exact cap.sh invocation)
 *)

open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

(* The executable object is read from the git-ignored `.bench` tree, which is
 * never committed, so its location is resolved at run time instead of being
 * pinned to this host: `TEKMERION_ROOT` names the repository root, and the
 * default is the repository-relative path below (run from the repository
 * root when the variable is unset). *)
let tekmerion_root =
  match Sys.getenv_opt "TEKMERION_ROOT" with
  | Some root when root <> "" -> root
  | _ -> ".";;
let bignum_montredc_object =
  Filename.concat tekmerion_root ".bench/s2n-bignum/arm/generic/bignum_montredc.o";;
let bignum_montredc_mc =
  define_from_elf "bignum_montredc_mc" bignum_montredc_object;;
let BIGNUM_MONTREDC_EXEC = ARM_MK_EXEC_RULE bignum_montredc_mc;;

(* ------------------------------------------------------------------------- *)
(* The decoded prologue transition, from the actual object.                   *)
(* ------------------------------------------------------------------------- *)

let MONTREDC_PROLOGUE_SIM = prove
 (`!pc (z:int64) (m:int64) (k:num) s.
      ALL (nonoverlapping (z,8 * k)) [(word pc,0x150); (m,8 * k)] /\
      aligned_bytes_loaded s (word pc) bignum_montredc_mc /\
      read PC s = word (pc + 0x80) /\
      read X1 s = z /\ read X4 s = m /\ read X0 s = word k
      ==> ensures arm
           (\s. aligned_bytes_loaded s (word pc) bignum_montredc_mc /\
                read PC s = word (pc + 0x80) /\
                read X1 s = z /\ read X4 s = m /\ read X0 s = word k)
           (\s. read PC s = word (pc + 0xa0))
           (MAYCHANGE [PC] ,, MAYCHANGE [X11] ,, MAYCHANGE [events] ,,
            MAYCHANGE [X9] ,, MAYCHANGE [X13] ,, MAYCHANGE [X12] ,,
            MAYCHANGE [X10] ,, MAYCHANGE [NF] ,, MAYCHANGE [ZF] ,,
            MAYCHANGE [CF] ,, MAYCHANGE [VF] ,, MAYCHANGE [X8])`,
  REPEAT STRIP_TAC THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  ENSURES_INIT_TAC "s0" THEN
  ARM_STEPS_TAC BIGNUM_MONTREDC_EXEC (1--8) THEN
  ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[MAYCHANGE_SING] THEN
  TRY(MONOTONE_MAYCHANGE_TAC));;

Printf.printf "MONTREDC_PROLOGUE_SIM hyps=%d stamp=[%s]\n%!"
  (List.length (hyp MONTREDC_PROLOGUE_SIM))
  (String.concat "; " (List.map string_of_int (stamp_of MONTREDC_PROLOGUE_SIM)));;

(* ------------------------------------------------------------------------- *)
(* The decoded entry cancellation, with the entry carry internal.             *)
(* ------------------------------------------------------------------------- *)

let BITVAL_DIV = prove
 (`!B x:num. 0 < B /\ x < 2 * B ==> bitval (B <= x) = x DIV B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `B <= x` THENL
   [ SUBGOAL_THEN `x DIV B = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC DIV_UNIQ THEN
        EXISTS_TAC `x - B:num` THEN CONJ_TAC THENL [ ASM_ARITH_TAC ; ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES];
     SUBGOAL_THEN `x DIV B = 0` SUBST1_TAC THENL
      [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `x:num` THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES] ]);;

let MONT_ENTRY_DIV = prove
 (`!B z0 q m0 low high:num.
     0 < B /\ z0 < B /\ low < B /\ m0 < B /\ q < B /\
     q * m0 = low + B * high /\
     (z0 + q * m0) MOD B = 0
     ==> z0 + q * m0 = B * (bitval (B <= z0 + low) + high)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `z0 + q * m0 = (z0 + low) + B * high` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN CONV_TAC NUM_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(z0 + low) MOD B = 0` ASSUME_TAC THENL
   [ SUBGOAL_THEN `z0 + q * m0 = (z0 + low) + B * high`
       (fun th -> ACCEPT_TAC (REWRITE_RULE[th; MOD_MULT_ADD]
                            (ASSUME `(z0 + q * m0) MOD B = 0`))) THEN
     FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `z0 + low < 2 * B` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `bitval (B <= z0 + low) = (z0 + low) DIV B` ASSUME_TAC THENL
   [ MATCH_MP_TAC BITVAL_DIV THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `z0 + low = B * ((z0 + low) DIV B)` ASSUME_TAC THENL
   [ MP_TAC (SPECL [`z0 + low:num`;`B:num`] (CONJUNCT2 DIVISION_SIMP)) THEN
     ASM_REWRITE_TAC[] THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC);;

Printf.printf "MONT_ENTRY_DIV hyps=%d stamp=[%s]\n%!"
  (List.length (hyp MONT_ENTRY_DIV))
  (String.concat "; " (List.map string_of_int (stamp_of MONT_ENTRY_DIV)));;

check_axioms ();;

let checked = [("MONTREDC_PROLOGUE_SIM", MONTREDC_PROLOGUE_SIM);
               ("MONT_ENTRY_DIV", MONT_ENTRY_DIV)];;
if List.for_all (fun (_,th) -> hyp th = []) checked
then Printf.printf "===MONTREDC_PASS_FIRST_HALF_OK===\n%!"
else failwith "MONTREDC_PASS: a theorem retained hypotheses";;

(* The remaining conjunct is named, not assumed.  Fail closed. *)
Printf.printf
 "MONTREDC_REMAINING=the arithmetic one-limb recurrence is proved as \
  MONT_BODY_STEP (conservation_check.ml, hyps=0); still open on the machine: \
  (i) instantiate its three DIVISION decompositions from the decoded \
  0xa4..0xc0 val/bitval outputs (s_k=(z_k+c_k+h_k), low/high of q*m_k, \
  s_k/c2 of s1+low); (ii) the store/index/branch 0xc0..0xd0 and the \
  induction over k=1..n-1; (iii) c_n < B, the outer source add R*a_j at \
  0xec in 0xd4..0xf8, and the final conditional reduction 0x108..0x14c.\n%!";;
failwith "MONTREDC_PASS_INCOMPLETE: prologue + entry + the arithmetic inner-loop recurrence are kernel-checked; the machine instantiation of the recurrence and the rest of the body are the remaining conjuncts";;
