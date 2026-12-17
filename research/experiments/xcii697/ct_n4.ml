open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_demont_dev_n4_mc =
  define_from_elf "bignum_demont_dev_n4_mc"
    "/mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_demont_dev_n4.o";;
let BIGNUM_DEMONT_DEV_N4_EXEC = ARM_MK_EXEC_RULE bignum_demont_dev_n4_mc;;

let full_spec = prove
 (`?f_events. !e pc (z:int64) (x:int64) (a:num).
      nonoverlapping (word pc,0x68) (z,8 * 4)
      ==> ensures arm
            (\s. aligned_bytes_loaded s (word pc) bignum_demont_dev_n4_mc /\
                 read PC s = word pc /\
                 C_ARGUMENTS [z; x] s /\
                 bignum_from_memory (x,4) s = a /\
                 read events s = e)
            (\s. read PC s = word (pc + 0x64) /\
                 ?e2. read events s = APPEND e2 e /\
                      e2 = f_events pc z x /\
                      memaccess_inbounds e2 [(x,32)] [(z,32)])
            (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8] ,,
             MAYCHANGE [memory :> bytes(z,8 * 4)] ,,
             MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`,
  PROVE_SAFETY_SPEC_TAC BIGNUM_DEMONT_DEV_N4_EXEC);;

Printf.printf "CT_N4_SAFETY hyps=%d stamp=[%s]\n%!"
  (List.length (hyp full_spec))
  (String.concat "; " (List.map string_of_int (stamp_of full_spec)));;

let CT_N4_TWO_RUN = prove
 (`!e pc (z:int64) (x:int64) a1 a2 (s1:armstate) (s2:armstate).
     nonoverlapping (word pc,0x68) (z,8 * 4) /\
     aligned_bytes_loaded s1 (word pc) bignum_demont_dev_n4_mc /\
     read PC s1 = word pc /\
     C_ARGUMENTS [z; x] s1 /\
     bignum_from_memory (x,4) s1 = a1 /\
     read events s1 = e /\
     aligned_bytes_loaded s2 (word pc) bignum_demont_dev_n4_mc /\
     read PC s2 = word pc /\
     C_ARGUMENTS [z; x] s2 /\
     bignum_from_memory (x,4) s2 = a2 /\
     read events s2 = e
     ==> ?fe:num->int64->int64->(uarch_event)list.
           eventually arm
             (\s. (read PC s = word (pc + 0x64) /\
                   ?e2. read events s = APPEND e2 e /\
                        e2 = fe pc z x /\
                        memaccess_inbounds e2 [(x,32)] [(z,32)]) /\
                  (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8] ,,
                   MAYCHANGE [memory :> bytes(z,8 * 4)] ,,
                   MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events]) s1 s) s1 /\
           eventually arm
             (\s. (read PC s = word (pc + 0x64) /\
                   ?e2. read events s = APPEND e2 e /\
                        e2 = fe pc z x /\
                        memaccess_inbounds e2 [(x,32)] [(z,32)]) /\
                  (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8] ,,
                   MAYCHANGE [memory :> bytes(z,8 * 4)] ,,
                   MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events]) s2 s) s2 /\
           !s1' s2'.
             (read PC s1' = word (pc + 0x64) /\
              ?e2. read events s1' = APPEND e2 e /\
                   e2 = fe pc z x /\
                   memaccess_inbounds e2 [(x,32)] [(z,32)]) /\
             (read PC s2' = word (pc + 0x64) /\
              ?e2. read events s2' = APPEND e2 e /\
                   e2 = fe pc z x /\
                   memaccess_inbounds e2 [(x,32)] [(z,32)])
             ==> read events s1' = read events s2' /\
                 read PC s1' = read PC s2'`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MP_TAC full_spec THEN
  DISCH_THEN(X_CHOOSE_THEN `fe:num->int64->int64->(uarch_event)list`
              (LABEL_TAC "FE")) THEN
  EXISTS_TAC `fe:num->int64->int64->(uarch_event)list` THEN
  CONJ_TAC THENL [
    USE_THEN "FE" (fun th ->
      let ev = REWRITE_RULE[ensures]
        (MATCH_MP
          (SPECL [`e:(uarch_event)list`; `pc:num`; `z:int64`; `x:int64`; `a1:num`] th)
          (ASSUME `nonoverlapping (word pc,0x68) (z:int64,8 * 4)`)) in
      let ev1 = SPEC `s1:armstate` ev in
      let pre_tm = fst (dest_imp (concl ev1)) in
      (fun (asl,g) ->
        let pre_th = end_itlist CONJ
          (List.map (fun part ->
            tryfind (fun entry ->
              let (_,h) = entry in
              if aconv (concl h) part then h else failwith "precondition part") asl)
            (conjuncts pre_tm)) in
        let ev_th = CONV_RULE (DEPTH_CONV BETA_CONV) (MATCH_MP ev1 pre_th) in
        MATCH_ACCEPT_TAC ev_th (asl,g)));
    CONJ_TAC THENL [
      USE_THEN "FE" (fun th ->
        let ev = REWRITE_RULE[ensures]
          (MATCH_MP
            (SPECL [`e:(uarch_event)list`; `pc:num`; `z:int64`; `x:int64`; `a2:num`] th)
            (ASSUME `nonoverlapping (word pc,0x68) (z:int64,8 * 4)`)) in
        let ev2 = SPEC `s2:armstate` ev in
        let pre_tm = fst (dest_imp (concl ev2)) in
        (fun (asl,g) ->
          let pre_th = end_itlist CONJ
            (List.map (fun part ->
              tryfind (fun entry ->
                let (_,h) = entry in
                if aconv (concl h) part then h else failwith "precondition part") asl)
              (conjuncts pre_tm)) in
          let ev_th = CONV_RULE (DEPTH_CONV BETA_CONV) (MATCH_MP ev2 pre_th) in
          MATCH_ACCEPT_TAC ev_th (asl,g)));
      REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[]
    ]
  ]);;

Printf.printf "CT_N4_TWO_RUN hyps=%d stamp=[%s]\n%!"
  (List.length (hyp CT_N4_TWO_RUN))
  (String.concat "; " (List.map string_of_int (stamp_of CT_N4_TWO_RUN)));;
check_axioms ();;
Printf.printf "CT_N4_SAFETY_OK\n%!";;
