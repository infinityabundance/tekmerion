W64_GEN_TAC `@@CMADD_P@@:num` THEN W64_GEN_TAC `@@CMADD_Z@@:num` THEN X_GEN_TAC `@@CMADD_D@@:num` THEN W64_GEN_TAC `@@CMADD_C@@:num` THEN W64_GEN_TAC `@@CMADD_N@@:num` THEN W64_GEN_TAC `@@CMADD_X@@:num` THEN X_GEN_TAC `@@CMADD_A@@:num` THEN X_GEN_TAC `pc:num` THEN REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst @@CMADD_EXEC@@] THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_CASES_TAC `MIN @@CMADD_P@@ @@CMADD_N@@ = 0` THENL [ ASM_CASES_TAC `@@CMADD_N@@ = 0` THENL [ UNDISCH_THEN `@@CMADD_N@@ = 0` SUBST_ALL_TAC THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `@@CMADD_A@@ = 0` ASSUME_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`]) THEN ASM_REWRITE_TAC[] ; SUBGOAL_THEN `@@CMADD_D@@ < 2 EXP (64 * @@CMADD_P@@)` ASSUME_TAC THENL [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0 = @@CMADD_D@@` (fun th -> REWRITE_TAC[GSYM th]) THENL [ RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; X86_STEPS_TAC @@CMADD_EXEC@@ (1--6) THEN SUBGOAL_THEN `read RIP s6 = word (pc + 0x@@CMADD_TRIP@@)` ASSUME_TAC THENL [ ASM_SIMP_TAC[VAL_WORD_0; ARITH_RULE `(@@CMADD_P@@:num < 0) <=> F`] ; ALL_TAC ] THEN X86_STEPS_TAC @@CMADD_EXEC@@ [7] THEN ENSURES_FINAL_STATE_TAC THEN @@CMADD_ZEROING_REWRITE_TAC@@ THEN ASM_SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; LOWDIGITS_SELF; HIGHDIGITS_ZERO] ] ] ; ASM_CASES_TAC `@@CMADD_P@@ = 0` THENL [ UNDISCH_THEN `@@CMADD_P@@ = 0` SUBST_ALL_TAC THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `@@CMADD_D@@ = 0` ASSUME_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`]) THEN ASM_REWRITE_TAC[] ; X86_STEPS_TAC @@CMADD_EXEC@@ (1--6) THEN SUBGOAL_THEN `read RIP s6 = word (pc + 0x@@CMADD_TRIP@@)` ASSUME_TAC THENL [ ASM_SIMP_TAC[VAL_WORD_0; ARITH_RULE `0 < @@CMADD_N@@ <=> ~(@@CMADD_N@@ = 0)`] ; ALL_TAC ] THEN X86_STEPS_TAC @@CMADD_EXEC@@ [7] THEN ENSURES_FINAL_STATE_TAC THEN @@CMADD_ZEROING_REWRITE_TAC@@ THEN ASM_SIMP_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; LOWDIGITS_0; READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`; ARITH_RULE `@@CMADD_N@@:num <= 0 <=> @@CMADD_N@@ = 0`] ] ; ASM_ARITH_TAC ] ]; ASM_CASES_TAC `MIN @@CMADD_P@@ @@CMADD_N@@ = 1` THENL [ (fun g -> try (
  ASM_CASES_TAC `@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@ = 0` THENL
   [ (fun g -> try (
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[SUB_0; SUB_REFL] THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R0_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R0_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R0_M1_BRIDGE" THEN
CMADD_M1_CAPTURE_TAC `@@CMADD_P@@ = 1` THEN

CMADD_MARK "R0_M1_PREP" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q1" CMADD_REGS THEN
CMADD_MARK "R0_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R0_M1_CF" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q2" CMADD_REGS THEN
CMADD_MARK "R0_M1_S2" THEN
CMADD_MARK "R0_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R0 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R0 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `@@CMADD_P@@ < @@CMADD_N@@` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_P@@ < @@CMADD_N@@`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R0 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `@@CMADD_N@@ = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `@@CMADD_P@@ <= @@CMADD_N@@` in
                         let b2n = findc `~(@@CMADD_P@@ < @@CMADD_N@@)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`@@CMADD_P@@:num`; `@@CMADD_N@@:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_N@@ = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(@@CMADD_P@@ < @@CMADD_N@@)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R0 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R0_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q9" CMADD_REGS THEN
CMADD_MARK "R0_M1_S9" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word @@CMADD_Z@@))`]) THEN
CMADD_QSTEPS_TAC @@CMADD_EXEC@@ CMADD_REGS (11--12) THEN
CMADD_MARK "R0_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX @@CMADD_PRE_DEC_Q@@` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX @@CMADD_PRE_DEC_Q@@ = word 1` in
      Printf.printf "ASSERTDBG R0 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R0 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF @@CMADD_M1_DEC_STATE@@` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX @@CMADD_PRE_DEC_Q@@ = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF @@CMADD_M1_DEC_STATE@@` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R0_M1_S13" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s0" CMADD_REGS THEN
CMADD_MARK "R0_M1_S0" THEN
SUBGOAL_THEN `0 < @@CMADD_N@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < @@CMADD_P@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_X@@,8 * @@CMADD_N@@)) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_X@@,@@CMADD_N@@) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit @@CMADD_A@@ 0 = val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `0:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_Q@@:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_Q@@ = @@CMADD_D@@`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word @@CMADD_Z@@) (word 8), @@CMADD_P@@ - 1) @@CMADD_PRE_ADD_Q@@` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_Q@@ =
   val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(@@CMADD_P@@ = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `@@CMADD_D@@ = val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`;
      `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
           (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
      `@@CMADD_PRE_ADD_Q@@:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
         (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                     ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `@@CMADD_P@@:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "@@CMADD_PRE_ADD_Q@@" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
      val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
         val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
   val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@`;
                 `word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) =
   val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@`; `word @@CMADD_C@@:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read @@CMADD_H@@ s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = bigdigit @@CMADD_A@@ 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
       (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) +
               bitval (read CF s0)) =
   @@CMADD_D@@ + @@CMADD_C@@ * val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
              (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
       `@@CMADD_D@@:num`; `R:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`; `@@CMADD_C@@:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `@@CMADD_C@@:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP 64 * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R0\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_P@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < @@CMADD_P@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < @@CMADD_P@@}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R0 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R0_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word 0` ASSUME_TAC THENL
 [ (fun g ->
     let (asl,_) = g in
     List.iter (fun (_,th) -> let s = string_of_term (concl th) in
       if String.length s <= 90 && (try ignore (find_term (fun u -> try fst(dest_const(fst(strip_comb u))) = "RDI" with _ -> false) (concl th)); true with _ -> false)
       then Printf.printf "RDIFACT: %s\n%!" s) asl;
     CMADD_DBG_GOALS "R0RDI" (ASM_REWRITE_TAC[!CMADD_M1_ONE; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R0" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word @@CMADD_Z@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word @@CMADD_X@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word @@CMADD_C@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read @@CMADD_I@@ s0 = word @@CMADD_P@@` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R0: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R0" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R0" (ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@]) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word 0`; `read RCX s0 = word 0`;
                `read RSI s0 = word @@CMADD_Z@@`; `read R8 s0 = word @@CMADD_X@@`;
                `read R9 s0 = word @@CMADD_C@@`; `read @@CMADD_I@@ s0 = word @@CMADD_P@@`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "@@CMADD_I@@" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R0: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R0_INIT" THEN
  SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` (LABEL_TAC "BND_A") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 < 2 EXP (64 * @@CMADD_P@@)` (LABEL_TAC "BND_MEM") THENL
   [ MP_TAC (ISPECL [`@@CMADD_P@@:num`; `word @@CMADD_Z@@:int64`; `s0:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < @@CMADD_P@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@ MOD (2 EXP (64 * @@CMADD_P@@))` (LABEL_TAC "NSUM") THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`@@CMADD_A@@:num`; `@@CMADD_P@@:num`] BIGDIGITSUM_WORKS_GEN) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_P@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * (@@CMADD_A@@ MOD 2 EXP (64 * @@CMADD_P@@))` (LABEL_TAC "INV0M") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R0_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S3" THEN
  SUBGOAL_THEN `read ZF s3` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[WORD_AND_REFL; VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S5" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[] THEN
  CMADD_MARK "R0_FINAL" THEN
  CMADD_PRINT_GOAL "R0_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R0_LOW_START" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`@@CMADD_P@@:num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
       `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
       `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`] CMADD_ROUTE0_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0M" ACCEPT_TAC ] THEN
     CMADD_MARK "R0_LOW_DONE" ;
     DISCH_TAC THEN
     CMADD_MARK "R0_HIGH_START" THEN
     SUBGOAL_THEN `@@CMADD_P@@ = @@CMADD_N@@:num` (LABEL_TAC "PEQ") THENL
      [ MATCH_MP_TAC (ARITH_RULE `!m n:num. m <= n /\ n <= m ==> m = n`) THEN
        CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CMADD_MARK "R0_H2" THEN
     SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_P@@)` (LABEL_TAC "BND_AP") THENL
      [ USE_THEN "PEQ" (fun peq -> USE_THEN "BND_A" (fun ba ->
          ACCEPT_TAC (REWRITE_RULE[SYM peq] ba))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H3" THEN
     SUBGOAL_THEN `nsum {j:num | j < @@CMADD_P@@} (\j. 2 EXP (64*j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
      [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN USE_THEN "BND_AP" ACCEPT_TAC ; ALL_TAC ] THEN
     CMADD_MARK "R0_H4" THEN
     SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_P@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
      [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H5" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * @@CMADD_P@@)) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`@@CMADD_P@@:num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
          `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
          `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0A" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     USE_THEN "HIGHDIV" (fun hd -> REWRITE_TAC[hd]) THEN
     CMADD_MARK "R0_H1" THEN
     MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN
     USE_THEN "BND_CARRY" ACCEPT_TAC THEN
     CMADD_MARK "R0_HIGH_DONE" ]
) g with e -> (Printf.printf "CMADD_M1_R0_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ;
     ASM_CASES_TAC `@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@ = 1` THENL
      [ (fun g -> try (
  CMADD_MARK "R1_START" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P2" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_N@@` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_P3" THEN
  SUBGOAL_THEN `@@CMADD_P@@ = @@CMADD_N@@ + 1` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P4" THEN
  REWRITE_TAC[SUB_0; SUB_REFL; ARITH_RULE `!n:num. (n + 1) - n = 1`;
              ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_P5" THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R1_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R1_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R1_M1_BRIDGE" THEN
CMADD_MARK "R1_M1_P1" THEN
CMADD_M1_CAPTURE_TAC `@@CMADD_N@@ = 1` THEN
CMADD_MARK "R1_M1_P2" THEN
SUBGOAL_THEN `~((@@CMADD_N@@ + 1) < @@CMADD_N@@)` (fun th -> LABEL_TAC "BRANCH_EQ" (EQF_INTRO th)) THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_P3" THEN

CMADD_MARK "R1_M1_PREP" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q1" CMADD_REGS THEN
CMADD_MARK "R1_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R1_M1_CF" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q2" CMADD_REGS THEN
CMADD_MARK "R1_M1_S2" THEN
CMADD_MARK "R1_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R1 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R1 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `@@CMADD_P@@ < @@CMADD_N@@` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_P@@ < @@CMADD_N@@`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R1 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `@@CMADD_N@@ = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `@@CMADD_P@@ <= @@CMADD_N@@` in
                         let b2n = findc `~(@@CMADD_P@@ < @@CMADD_N@@)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`@@CMADD_P@@:num`; `@@CMADD_N@@:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_N@@ = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(@@CMADD_P@@ < @@CMADD_N@@)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R1 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R1_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q9" CMADD_REGS THEN
CMADD_MARK "R1_M1_S9" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word @@CMADD_Z@@))`]) THEN
CMADD_QSTEPS_TAC @@CMADD_EXEC@@ CMADD_REGS (11--12) THEN
CMADD_MARK "R1_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX @@CMADD_PRE_DEC_Q@@` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX @@CMADD_PRE_DEC_Q@@ = word 1` in
      Printf.printf "ASSERTDBG R1 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R1 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF @@CMADD_M1_DEC_STATE@@` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX @@CMADD_PRE_DEC_Q@@ = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF @@CMADD_M1_DEC_STATE@@` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R1_M1_S13" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s0" CMADD_REGS THEN
CMADD_MARK "R1_M1_S0" THEN
SUBGOAL_THEN `0 < @@CMADD_N@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < (@@CMADD_N@@ + 1)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * (@@CMADD_N@@ + 1) < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `(@@CMADD_N@@ + 1):num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_X@@,8 * @@CMADD_N@@)) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_X@@,@@CMADD_N@@) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit @@CMADD_A@@ 0 = val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `0:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_Q@@:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) @@CMADD_PRE_ADD_Q@@ = @@CMADD_D@@`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word @@CMADD_Z@@) (word 8), (@@CMADD_N@@ + 1) - 1) @@CMADD_PRE_ADD_Q@@` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) @@CMADD_PRE_ADD_Q@@ =
   val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~((@@CMADD_N@@ + 1) = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `@@CMADD_D@@ = val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 =
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `(@@CMADD_N@@ + 1):num`;
      `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
           (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
      `@@CMADD_PRE_ADD_Q@@:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
         (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                     ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `(@@CMADD_N@@ + 1):num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "@@CMADD_PRE_ADD_Q@@" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
      val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
         val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
   val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@`;
                 `word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) =
   val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@`; `word @@CMADD_C@@:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read @@CMADD_H@@ s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = bigdigit @@CMADD_A@@ 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
       (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) +
               bitval (read CF s0)) =
   @@CMADD_D@@ + @@CMADD_C@@ * val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
              (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
       `@@CMADD_D@@:num`; `R:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`; `@@CMADD_C@@:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `@@CMADD_C@@:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 + 2 EXP 64 * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R1\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < @@CMADD_N@@}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R1 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R1_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word 1` ASSUME_TAC THENL
 [ (fun g ->
     let n1 = !CMADD_M1_ONE in
     let wsub = MATCH_MP (ISPECL [`1 + 1`; `1`] CMADD_WORD_SUB_WORD)
                   (ARITH_RULE `1 <= 1 + 1`) in
     let wsub = REWRITE_RULE[ARITH_RULE `(1 + 1) - 1 = 1`] wsub in
     CMADD_DBG_GOALS "R1RDI" (ASM_REWRITE_TAC[n1; wsub; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R1" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word @@CMADD_Z@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word @@CMADD_X@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word @@CMADD_C@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read @@CMADD_I@@ s0 = word @@CMADD_N@@` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R1: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R1" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R1" (ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@]) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word 1`; `read RCX s0 = word 0`;
                `read RSI s0 = word @@CMADD_Z@@`; `read R8 s0 = word @@CMADD_X@@`;
                `read R9 s0 = word @@CMADD_C@@`; `read @@CMADD_I@@ s0 = word @@CMADD_N@@`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "@@CMADD_I@@" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R1: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R1_INIT" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * (@@CMADD_N@@ + 1) < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `(@@CMADD_N@@ + 1):num`] @@CMADD_NO_BOUND@@) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R1_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_1; VAL_WORD_0; ARITH_RULE `~(1 = 0)`] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S4" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_REGS THEN
  CMADD_MARK "R1_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0)))) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5) = val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0` in
      let y = `(word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_ADDREL" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s6" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s7" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s8" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S8" THEN
  SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1") THENL
   [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s9" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S9" THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s10" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s11" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S11" THEN
  SUBGOAL_THEN `@@CMADD_N@@ < @@CMADD_N@@ + 1` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `(@@CMADD_N@@ + 1):num`; `@@CMADD_N@@:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < @@CMADD_N@@ + 1 /\ ~(j = @@CMADD_N@@) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@))):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `(@@CMADD_N@@ + 1):num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `(@@CMADD_N@@ + 1):num`; `@@CMADD_N@@:num`;
        `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (@@CMADD_N@@ + 1)) = 2 EXP (64 * @@CMADD_N@@) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (@@CMADD_N@@ + 1) = 64 * @@CMADD_N@@ + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R1_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) =
    val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R1_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)) +
    2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R1_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * @@CMADD_N@@)`; `2 EXP (64 * (@@CMADD_N@@ + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0)`; `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0`;
       `bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `bitval (read CF s9)`; `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 < 2 EXP (64 * (@@CMADD_N@@ + 1))` (LABEL_TAC "BND_MEM9") THENL
   [ MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `word @@CMADD_Z@@:int64`; `s9:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 = read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5` (LABEL_TAC "MEM95") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5 < 2 EXP (64 * (@@CMADD_N@@ + 1))` (LABEL_TAC "BND_MEM5") THENL
   [ USE_THEN "BND_MEM9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV5") THENL
   [ USE_THEN "INV9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_FINAL" THEN
  CMADD_PRINT_GOAL "R1_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R1_LOW" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
       `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5`;
       `bitval (read CF s9)`] CMADD_FINAL_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
     CMADD_MARK "R1_HIGH" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * (@@CMADD_N@@ + 1))) = bitval (read CF s9)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
          `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5`;
          `bitval (read CF s9)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     CMADD_MARK "R1_HIGHDIV" THEN
     ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0; ARITH_RULE `2 EXP 64 = 18446744073709551616`] ]
) g with e -> (Printf.printf "CMADD_M1_R1_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ;
        SUBGOAL_THEN `2 <= @@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
 ENSURES_WHILE_PADOWN_TAC `(@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@) - 1` `0` `pc + 0x@@CMADD_TAIL_HEAD@@` `pc + 0x@@CMADD_TAIL_TEST@@` `\i s. (read RDI s = word i /\ read @@CMADD_I@@ s = word (@@CMADD_P@@ - i) /\ read RSI s = word @@CMADD_Z@@ /\ read R8 s = word @@CMADD_X@@ /\ read R9 s = word @@CMADD_C@@ /\ bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s + 2 EXP (64 * (@@CMADD_P@@ - i)) * bitval (read CF s) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@ /\ read @@CMADD_H@@ s = word 0) /\ (read ZF s <=> (read RDI s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try (
  CMADD_MARK "R2_START" THEN
  SUBGOAL_THEN `2 <= @@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P1" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_N@@` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_P2" THEN
  SUBGOAL_THEN `@@CMADD_P@@ - (@@CMADD_P@@ - @@CMADD_N@@ - 1) = @@CMADD_N@@ + 1` (LABEL_TAC "ARITH_P") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 <= @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "LE2") THENL [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "LE1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= @@CMADD_P@@ - @@CMADD_N@@ - 1` (LABEL_TAC "LE1_SUB") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P3" THEN
  REWRITE_TAC[SUB_0] THEN
  CMADD_MARK "R2_P4" THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R2_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R2_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R2_M1_BRIDGE" THEN
CMADD_MARK "R2_M1_P1" THEN
CMADD_M1_CAPTURE_TAC `@@CMADD_N@@ = 1` THEN
CMADD_MARK "R2_M1_P2" THEN
SUBGOAL_THEN `~(@@CMADD_P@@ < @@CMADD_N@@)` (fun th -> LABEL_TAC "BRANCH_EQ" (EQF_INTRO th)) THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_P3" THEN

CMADD_MARK "R2_M1_PREP" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q1" CMADD_REGS THEN
CMADD_MARK "R2_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R2_M1_CF" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q2" CMADD_REGS THEN
CMADD_MARK "R2_M1_S2" THEN
CMADD_MARK "R2_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R2 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R2 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `@@CMADD_P@@ < @@CMADD_N@@` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_P@@ < @@CMADD_N@@`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R2 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `@@CMADD_N@@ = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `@@CMADD_P@@ <= @@CMADD_N@@` in
                         let b2n = findc `~(@@CMADD_P@@ < @@CMADD_N@@)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`@@CMADD_P@@:num`; `@@CMADD_N@@:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `@@CMADD_N@@ = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(@@CMADD_P@@ < @@CMADD_N@@)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R2 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R2_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q9" CMADD_REGS THEN
CMADD_MARK "R2_M1_S9" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word @@CMADD_Z@@))`]) THEN
CMADD_QSTEPS_TAC @@CMADD_EXEC@@ CMADD_REGS (11--12) THEN
CMADD_MARK "R2_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX @@CMADD_PRE_DEC_Q@@` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX @@CMADD_PRE_DEC_Q@@ = word 1` in
      Printf.printf "ASSERTDBG R2 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R2 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF @@CMADD_M1_DEC_STATE@@` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX @@CMADD_PRE_DEC_Q@@ = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF @@CMADD_M1_DEC_STATE@@` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R2_M1_S13" THEN
X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s0" CMADD_REGS THEN
CMADD_MARK "R2_M1_S0" THEN
SUBGOAL_THEN `0 < @@CMADD_N@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < @@CMADD_P@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 CMADD_MARK "R2_B7" THEN SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_X@@,8 * @@CMADD_N@@)) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_X@@,@@CMADD_N@@) @@CMADD_SRC_X_Q@@ = @@CMADD_A@@` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit @@CMADD_A@@ 0 = val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `0:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_Q@@:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_Q@@ = @@CMADD_D@@`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word @@CMADD_Z@@) (word 8), @@CMADD_P@@ - 1) @@CMADD_PRE_ADD_Q@@` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_Q@@ =
   val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(@@CMADD_P@@ = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `@@CMADD_D@@ = val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`;
      `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
           (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
      `@@CMADD_PRE_ADD_Q@@:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
         (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                     ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `@@CMADD_P@@:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "@@CMADD_PRE_ADD_Q@@" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
      val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
         val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@) +
   val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@`;
                 `word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) =
   val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@`; `word @@CMADD_C@@:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read @@CMADD_H@@ s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = bigdigit @@CMADD_A@@ 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
       (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) +
               bitval (read CF s0)) =
   @@CMADD_D@@ + @@CMADD_C@@ * val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_Q@@)
              (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64))`;
       `@@CMADD_D@@:num`; `R:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`; `@@CMADD_C@@:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@) * @@CMADD_C@@):int128)):int64)`;
       `@@CMADD_C@@:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_Q@@` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP 64 * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R2\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R2_B4" THEN SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < @@CMADD_N@@}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R2 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R2_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word (@@CMADD_P@@ - @@CMADD_N@@)` ASSUME_TAC THENL
 [ (fun g ->
     let (asl,_) = g in
     let n1 = !CMADD_M1_ONE in
     let le = snd (find (fun (_,th) ->
         try aconv (concl th) `2 <= @@CMADD_P@@ - @@CMADD_N@@` with _ -> false) asl) in
     let le1p = MATCH_MP (ARITH_RULE `!a b:num. 2 <= a - b ==> 1 <= a`) le in
     let wsub = MATCH_MP (ISPECL [`@@CMADD_P@@:num`; `1`] CMADD_WORD_SUB_WORD) le1p in
     CMADD_DBG_GOALS "R2RDI" (ASM_REWRITE_TAC[n1; wsub; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R2" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word @@CMADD_Z@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word @@CMADD_X@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word @@CMADD_C@@` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read @@CMADD_I@@ s0 = word @@CMADD_N@@` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R2: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R2" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R2" (ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@]) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word (@@CMADD_P@@ - @@CMADD_N@@)`; `read RCX s0 = word 0`;
                `read RSI s0 = word @@CMADD_Z@@`; `read R8 s0 = word @@CMADD_X@@`;
                `read R9 s0 = word @@CMADD_C@@`; `read @@CMADD_I@@ s0 = word @@CMADD_N@@`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "@@CMADD_I@@" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R2: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R2_INIT" THEN
  CMADD_MARK "R2_B1" THEN SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  CMADD_MARK "R2_B2" THEN SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  CMADD_MARK "R2_B3" THEN SUBGOAL_THEN `nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_B5" THEN SUBGOAL_THEN `@@CMADD_P@@ - @@CMADD_N@@ < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_B6" THEN SUBGOAL_THEN `val (word (@@CMADD_P@@ - @@CMADD_N@@):int64) = @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "VAL_PN") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R2_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_0] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE2 THEN USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S4" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_REGS THEN
  CMADD_MARK "R2_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0)))) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5) = val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0` in
      let y = `(word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_ADDREL" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s6" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s7" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s8" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S8" THEN
  SUBGOAL_THEN `word_sub (word (@@CMADD_P@@ - @@CMADD_N@@):int64) (word 1) = word (@@CMADD_P@@ - @@CMADD_N@@ - 1)` (LABEL_TAC "WSUB_R") THENL
   [ (fun g -> let (_,w) = g in Printf.printf "WSUBR_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN USE_THEN "LE1" (fun th -> Printf.printf "LE1: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `@@CMADD_P@@ - @@CMADD_N@@ - 1 < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (@@CMADD_P@@ - @@CMADD_N@@ - 1):int64) = @@CMADD_P@@ - @@CMADD_N@@ - 1` (LABEL_TAC "VAL_SUB_R") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN
     (fun g -> let (_,w) = g in Printf.printf "NE0_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC CMADD_NE0_OF_GE1 THEN USE_THEN "LE1_SUB" (fun th -> Printf.printf "LE1SUB: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(@@CMADD_P@@ - @@CMADD_N@@ <= 1)` (fun th -> ASSUME_TAC (EQF_INTRO th)) THENL
   [ (fun g -> let (_,w) = g in Printf.printf "LE2_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC (ARITH_RULE `!x:num. 2 <= x ==> ~(x <= 1)`) THEN USE_THEN "LE2" (fun th -> Printf.printf "LE2: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s9" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S9" THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  CMADD_MARK "R2_R11" THEN
  SUBGOAL_THEN `word_add (word @@CMADD_N@@:int64) (word 1) = word (@@CMADD_N@@ + 1)` (LABEL_TAC "WADD_R") THENL
   [ REWRITE_TAC[CMADD_WORD_ADD_WORD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_WADD" THEN
  SUBGOAL_THEN `@@CMADD_N@@ < @@CMADD_P@@` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_JLT" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < @@CMADD_P@@ /\ ~(j = @@CMADD_N@@) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@))):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `@@CMADD_P@@:num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           USE_THEN "JLT" ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s9 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`;
        `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (@@CMADD_N@@ + 1)) = 2 EXP (64 * @@CMADD_N@@) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (@@CMADD_N@@ + 1) = 64 * @@CMADD_N@@ + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) =
    val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R2_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)) +
    2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s9 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R2_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * @@CMADD_N@@)`; `2 EXP (64 * (@@CMADD_N@@ + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0)`; `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0`;
       `bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `bitval (read CF s9)`; `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  CMADD_MARK "R2_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0] THEN
  CMADD_MARK "R2_FINAL" THEN
  CMADD_PRINT_GOAL "R2_GOAL" THEN
  ASM_REWRITE_TAC[CMADD_WORD_ADD_WORD]
) g with e -> (Printf.printf "CMADD_M1_R2_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
   SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` (LABEL_TAC "K_LE_P") THENL
    [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
    [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
      REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `@@CMADD_P@@ - (i + 1) < @@CMADD_P@@` (LABEL_TAC "J_LT_P") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `@@CMADD_P@@ - (i + 1) < 2 EXP 64` (LABEL_TAC "J_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "I_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(@@CMADD_P@@ - (i + 1)) + 1 = @@CMADD_P@@ - i` (LABEL_TAC "J_SUC") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--3) THEN
   CMADD_MARK "TAIL_STEPS" THEN
   SUBGOAL_THEN `val (word (@@CMADD_P@@ - (i + 1)):int64) = @@CMADD_P@@ - (i + 1)` (LABEL_TAC "VALJ") THENL
    [ CMADD_CHK "VALJ" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
   SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
    [ CMADD_CHK "VALI" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
    [ CMADD_CHK "WSUB1" (ASM_SIMP_TAC[CMADD_WORD_SUB_WORD]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_add (word (@@CMADD_P@@ - (i + 1)):int64) (word 1) = word (@@CMADD_P@@ - i)` (LABEL_TAC "WADD1") THENL
    [ CMADD_CHK "WADD1" (REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
      USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word_sub (word (i + 1):int64) (word 1)` (LABEL_TAC "RDI3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_I@@ s3 = word_add (word (@@CMADD_P@@ - (i + 1)):int64) (word 1)` (LABEL_TAC "R10_3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
    [ USE_THEN "VALI" (fun vi ->
        ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word i` (LABEL_TAC "RDI3") THENL
    [ USE_THEN "RDI3RAW" (fun r -> USE_THEN "WSUB1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_I@@ s3 = word (@@CMADD_P@@ - i)` (LABEL_TAC "R10_3") THENL
    [ USE_THEN "R10_3RAW" (fun r -> USE_THEN "WADD1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> read RDI s3 = word 0` (LABEL_TAC "ZFEQ") THENL
    [ USE_THEN "ZF3RAW" (fun zf -> USE_THEN "RDI3RAW" (fun rc -> USE_THEN "WSUB1" (fun ws -> USE_THEN "VALI" (fun vi -> USE_THEN "WL0" (fun wl ->
        let zf' = REWRITE_RULE[ws; vi] zf in
        let rc' = REWRITE_RULE[ws] rc in
        let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
        ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
      ALL_TAC ] THEN
   USE_THEN "WSUB1" (fun w1 -> USE_THEN "WADD1" (fun w2 ->
     RULE_ASSUM_TAC(REWRITE_RULE[w1; w2]) THEN
     ASSUME_TAC w1 THEN ASSUME_TAC w2 THEN
     REWRITE_TAC[w1; w2])) THEN
   CMADD_MARK "TAIL_NORM" THEN
   SUBGOAL_THEN `read RIP s3 = word (pc + @@CMADD_TAIL_TEST_DEC@@)` (LABEL_TAC "RIP3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RSI s3 = word @@CMADD_Z@@` (LABEL_TAC "RSI3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R8 s3 = word @@CMADD_X@@` (LABEL_TAC "R8_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R9 s3 = word @@CMADD_C@@` (LABEL_TAC "R9_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_H@@ s3 = word 0` (LABEL_TAC "R11_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   CMADD_MARK "TAIL_REGS" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * bitval (read CF s0) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3 =
     word_add (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0)
              (word (bitval (read CF s0)))` (LABEL_TAC "UPD") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + 0 + bitval (read CF s0)` (LABEL_TAC "CF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + bitval (read CF s0)` (LABEL_TAC "CF3") THENL
    [ USE_THEN "CF3RAW" (fun raw -> ACCEPT_TAC (REWRITE_RULE[ARITH_RULE `!a b:num. a + 0 + b = a + b`] raw)) ; ALL_TAC ] THEN
   SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + bitval (read CF s0) =
     2 EXP 64 * bitval (read CF s3) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)` (LABEL_TAC "ADCREL") THENL
    [ USE_THEN "UPD" (fun upd -> USE_THEN "CF3" (fun cf3 ->
        let th = ISPECL [`read CF s0`; `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0`] ACCUMULATE_ADC_0 in
        let th = REWRITE_RULE[VAL_WORD_BITVAL] th in
        let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf3) in
        let upd' = AP_TERM `val:int64->num` upd in
        ACCEPT_TAC (REWRITE_RULE[SYM cfbit; SYM upd'] th))) ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_ARITH" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
     2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + (bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)` (LABEL_TAC "PREDEC") THENL
    [ USE_THEN "J_LT_P" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(@@CMADD_P@@ - (i + 1)):num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `!j:num. j < @@CMADD_P@@ /\ ~(j = @@CMADD_P@@ - (i + 1)) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s3 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
    [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
      SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1))))):int64,8)
                                   ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
       [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
         EXISTS_TAC `@@CMADD_P@@:num` THEN
         REPEAT CONJ_TAC THENL
          [ USE_THEN "BND_8P" ACCEPT_TAC ;
            USE_THEN "J_LT_P" ACCEPT_TAC ;
            FIRST_ASSUM ACCEPT_TAC ;
            SIMPLE_ARITH_TAC ] ;
         ALL_TAC ] THEN
      CMADD_FLIP_WRITES_TAC ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_OTHER" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3 =
     2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3) + (bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)` (LABEL_TAC "FRAME") THENL
    [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(@@CMADD_P@@ - (i + 1)):num`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)`;
         `s0:x86state`; `s3:x86state`;
         `(bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
      REPEAT CONJ_TAC THENL
       [ USE_THEN "J_LT_P" ACCEPT_TAC ;
         MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3` VAL_BOUND_64) ;
         MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3` WORD_VAL)) ;
         USE_THEN "OTHER" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_FRAME" THEN
   SUBGOAL_THEN `2 EXP (64 * (@@CMADD_P@@ - i)) = 2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
    [ USE_THEN "J_SUC" (fun e ->
        REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
        REFL_TAC) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3 + 2 EXP (64 * (@@CMADD_P@@ - i)) * bitval (read CF s3) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "POSTINV") THENL
    [ MATCH_MP_TAC (ISPECL [
         `2 EXP 64`; `2 EXP (64 * (@@CMADD_P@@ - (i + 1)))`; `2 EXP (64 * (@@CMADD_P@@ - i))`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0)`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)`;
         `bitval (read CF s0)`; `bitval (read CF s3)`;
         `(bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)`;
         `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
         `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3`;
         `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_ALGEBRA) THEN
      REPEAT CONJ_TAC THENL
       [ REFL_TAC ;
         USE_THEN "QBP" ACCEPT_TAC ;
         USE_THEN "ADCREL" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ;
         USE_THEN "FRAME" ACCEPT_TAC ;
         USE_THEN "INV0" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_POSTINV" THEN
   CMADD_PRINT_GOAL "TAIL_BEFORE_FINAL" THEN
   ENSURES_FINAL_STATE_TAC THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_FINALSTATE" THEN
   ASM_REWRITE_TAC[] THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_ASM" THEN
   CMADD_MARK "TAIL_PRES_FINAL"
  ) g with e -> (print_string ("CMADD_TPRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC @@CMADD_EXEC@@ (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_TBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (GHOST_INTRO_TAC `carry:bool` `read CF` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN REWRITE_TAC[NOT_CLAUSES] THEN REFL_TAC; ALL_TAC] THEN SUBGOAL_THEN `read @@CMADD_H@@ s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * @@CMADD_P@@)) = bitval carry /\ (@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) MOD (2 EXP (64 * @@CMADD_P@@)) = bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0` STRIP_ASSUME_TAC THENL [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; ALL_TAC ] THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]) THEN X86_STEPS_TAC @@CMADD_EXEC@@ (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]) g with e -> (print_string ("CMADD_TERMINAL_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))  ] ] ]
) g with e -> (print_string ("CMADD_MIN1_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)); SUBGOAL_THEN `0 < MIN @@CMADD_P@@ @@CMADD_N@@ - 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN ENSURES_WHILE_PADOWN_TAC `MIN @@CMADD_P@@ @@CMADD_N@@ - 1` `0` `pc + 0x@@CMADD_HEAD@@` `pc + 0x@@CMADD_TEST@@` `\i s. (read RCX s = word i /\ read RDI s = word (p - MIN p n) /\ read RSI s = word z /\ read R8 s = word x /\ read R9 s = word c /\ read @@CMADD_I@@ s = word (MIN p n - i) /\ bignum_from_memory (word z,p) s + 2 EXP (64 * (MIN p n - i)) * (val (read @@CMADD_H@@ s) + bitval (read CF s)) = d + c * nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) /\ (!l. (MIN p n - i) <= l /\ l < MIN p n ==> val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s) = bigdigit @@CMADD_A@@ l) /\ @@CMADD_A@@ < 2 EXP (64 * n) /\ val (read @@CMADD_H@@ s) + bitval (read CF s) < 2 EXP 64) /\ ((read @@CMADD_I@@ s = word (MIN p n - i)) /\ (read ZF s <=> read RCX s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try
  (ASM_CASES_TAC `@@CMADD_P@@ < @@CMADD_N@@` THENL [
     ((SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` SUBST_ALL_TAC THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--9) THEN
 X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s10"
   (CMADD_REGS @ [`(memory :> bytes64 (word @@CMADD_Z@@))`]) THEN
 X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (11--14) THEN CMADD_MARK "STEPS" THEN
 SUBGOAL_THEN `0 < @@CMADD_N@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < @@CMADD_P@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_X@@,8 * @@CMADD_N@@)) @@CMADD_SRC_X_S@@ = @@CMADD_A@@` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_X@@,@@CMADD_N@@) @@CMADD_SRC_X_S@@ = @@CMADD_A@@` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit @@CMADD_A@@ 0 = val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `0:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_S@@:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_S@@ = @@CMADD_D@@`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word @@CMADD_Z@@) (word 8), @@CMADD_P@@ - 1) @@CMADD_PRE_ADD_S@@` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_S@@ =
   val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(@@CMADD_P@@ = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `@@CMADD_D@@ = val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s14 =
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`;
      `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
           (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`;
      `@@CMADD_PRE_ADD_S@@:x86state`; `s14:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
         (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                     ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `@@CMADD_P@@:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "@@CMADD_PRE_ADD_S@@" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
      val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) =
   bitval (read CF s14)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s14 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
         val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
   val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64) =
   2 EXP 64 * bitval (read CF s14) +
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@`;
                 `word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) =
   val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@`; `word @@CMADD_C@@:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s14) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read @@CMADD_H@@ s14 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `word_sub (word @@CMADD_P@@:int64) (word 1) = word (@@CMADD_P@@ - 1)`
   (LABEL_TAC "WSUBM1") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 SUBGOAL_THEN `word_sub (word @@CMADD_P@@:int64) (word @@CMADD_P@@) = word (@@CMADD_P@@ - @@CMADD_P@@)`
   (LABEL_TAC "WSUBPM") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 VAL_INT64_TAC `@@CMADD_P@@ - 1` THEN
 CMADD_MARK "S_SUBWORDS" THEN
 SUBGOAL_THEN `~(@@CMADD_P@@ - 1 = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `@@CMADD_P@@ - (@@CMADD_P@@ - 1) = 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = bigdigit @@CMADD_A@@ 0` ASSUME_TAC THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `@@CMADD_P@@ - @@CMADD_P@@ = 0` (fun th -> REWRITE_TAC[th]) THENL [ARITH_TAC; ALL_TAC] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
       (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) +
               bitval (read CF s14)) =
   @@CMADD_D@@ + @@CMADD_C@@ * val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
              (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`;
       `@@CMADD_D@@:num`; `R:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`; `@@CMADD_C@@:num`;
       `bitval (read CF s14)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)`;
       `@@CMADD_C@@:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s14) + bitval (read CF s14) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s14` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 @@CMADD_PINIT_FINAL_REWRITE@@ THEN
 CONJ_TAC THENL [
   (USE_THEN "ALGCONCL" (fun alg ->
 USE_THEN "DREL" (fun drel ->
 USE_THEN "CFBITPOS" (fun cfb ->
   REWRITE_TAC[ARITH_RULE `64 * 1 = 64`;
               ARITH_RULE `18446744073709551616 = 2 EXP 64`;
               WORD_ADD_0; cfb; SYM drel] THEN
   (fun g ->
      let (_,w) = g in
      let (l,r) = dest_eq w in
      let (al,ar) = dest_eq (concl alg) in
      Printf.printf "CLOSE_CHK: LHS_EQ=%b RHS_EQ=%b\nL: %s\nA: %s\n%!"
        (aconv l al) (aconv r ar) (string_of_term l) (string_of_term al);
      if aconv l al && aconv r ar then ACCEPT_TAC alg g
      else if aconv r ar then
        (try ACCEPT_TAC (TRANS (ARITH_RULE (mk_eq (l,al))) alg) g
         with e -> Printf.printf "CLOSE_FAIL_ARITH: %s\n%!" (Printexc.to_string e); ALL_TAC g)
      else ALL_TAC g)))));
   (X_GEN_TAC `l:num` THEN STRIP_TAC THEN
CMADD_MARK "P_L" THEN
SUBGOAL_THEN `l < @@CMADD_P@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTP" THEN
SUBGOAL_THEN `l < @@CMADD_N@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTN" THEN
SUBGOAL_THEN `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@ \/ nonoverlapping_modulo (2 EXP 64) (@@CMADD_X@@,8 * @@CMADD_N@@) (@@CMADD_Z@@,8 * @@CMADD_P@@)`
  (LABEL_TAC "NOXZ") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
CMADD_MARK "P_NOXZ" THEN
SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) s14 =
              read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@`
  (LABEL_TAC "MEMR") THENL
 [ (ASM_CASES_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` THENL
     [ SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
          EXISTS_TAC `@@CMADD_P@@:num` THEN
          REPEAT CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                    ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
       SUBGOAL_THEN `nonoverlapping_modulo (2 EXP 64) (@@CMADD_Z@@,8 * @@CMADD_P@@) (@@CMADD_X@@,8 * @@CMADD_N@@)`
         (LABEL_TAC "NOMOD") THENL
        [ USE_THEN "NOXZ" DISJ_CASES_TAC THENL
           [ CMADD_CONTR_EQ_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` ;
             REWRITE_TAC[NONOVERLAPPING_MODULO_SYM] THEN FIRST_ASSUM ACCEPT_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                    ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`]
            (ISPECL [`@@CMADD_Z@@:num`; `@@CMADD_X@@:num`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`; `0:num`; `l:num`]
              CMADD_LIMBS_NONOVERLAPPING_CROSS)) THEN
          REPEAT CONJ_TAC THENL
           [ USE_THEN "NOMOD" ACCEPT_TAC ;
             SIMPLE_ARITH_TAC ;
             SIMPLE_ARITH_TAC ] ;
          ALL_TAC ]
     ]) THEN CMADD_FLIP_WRITES_TAC ;
   ALL_TAC ] THEN
CMADD_MARK "P_MEMR" THEN
SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) s14) =
              val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@)`
  (LABEL_TAC "MEMEQ") THENL
 [ USE_THEN "MEMR" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
CMADD_MARK "P_MEMEQ" THEN
SUBGOAL_THEN `bigdigit @@CMADD_A@@ l =
  val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@)`
  (LABEL_TAC "SRCL7") THENL
 [ MATCH_MP_TAC (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `l:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_S@@:x86state`]
     CMADD_BIGDIGIT_BYTES64) THEN
   CONJ_TAC THENL [ USE_THEN "SRCB" ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
   ALL_TAC ] THEN
CMADD_MARK "P_SRCL7" THEN
USE_THEN "MEMEQ" (fun me -> USE_THEN "SRCL7" (fun sl ->
  ACCEPT_TAC (TRANS me (SYM sl)))))
 ]
)
) ;
     ((SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_N@@` SUBST_ALL_TAC THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--9) THEN
 X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s10"
   (CMADD_REGS @ [`(memory :> bytes64 (word @@CMADD_Z@@))`]) THEN
 X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (11--14) THEN CMADD_MARK "STEPS" THEN
 SUBGOAL_THEN `0 < @@CMADD_N@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < @@CMADD_P@@` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_X@@,8 * @@CMADD_N@@)) @@CMADD_SRC_X_S@@ = @@CMADD_A@@` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word @@CMADD_X@@,@@CMADD_N@@) @@CMADD_SRC_X_S@@ = @@CMADD_A@@` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit @@CMADD_A@@ 0 = val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `0:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_S@@:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_S@@ = @@CMADD_D@@`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word @@CMADD_Z@@) (word 8), @@CMADD_P@@ - 1) @@CMADD_PRE_ADD_S@@` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_PRE_ADD_S@@ =
   val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(@@CMADD_P@@ = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `@@CMADD_D@@ = val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s14 =
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`;
      `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
           (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`;
      `@@CMADD_PRE_ADD_S@@:x86state`; `s14:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
         (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                     ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `@@CMADD_P@@:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "@@CMADD_PRE_ADD_S@@" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
      val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) =
   bitval (read CF s14)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s14 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
         val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@) +
   val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64) =
   2 EXP 64 * bitval (read CF s14) +
   val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
        (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@`;
                 `word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) =
   val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@`; `word @@CMADD_C@@:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s14) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read @@CMADD_H@@ s14 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `word_sub (word @@CMADD_N@@:int64) (word 1) = word (@@CMADD_N@@ - 1)`
   (LABEL_TAC "WSUBM1") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 SUBGOAL_THEN `word_sub (word @@CMADD_P@@:int64) (word @@CMADD_N@@) = word (@@CMADD_P@@ - @@CMADD_N@@)`
   (LABEL_TAC "WSUBPM") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 VAL_INT64_TAC `@@CMADD_N@@ - 1` THEN
 CMADD_MARK "S_SUBWORDS" THEN
 SUBGOAL_THEN `~(@@CMADD_N@@ - 1 = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `@@CMADD_N@@ - (@@CMADD_N@@ - 1) = 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = bigdigit @@CMADD_A@@ 0` ASSUME_TAC THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
       (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) +
               bitval (read CF s14)) =
   @@CMADD_D@@ + @@CMADD_C@@ * val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word @@CMADD_Z@@)) @@CMADD_PRE_ADD_S@@)
              (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64))`;
       `@@CMADD_D@@:num`; `R:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`; `@@CMADD_C@@:num`;
       `bitval (read CF s14)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@) * @@CMADD_C@@):int128)):int64)`;
       `@@CMADD_C@@:num`; `val (read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word @@CMADD_X@@)) @@CMADD_SRC_X_S@@` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s14) + bitval (read CF s14) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s14` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 @@CMADD_PINIT_FINAL_REWRITE@@ THEN
 CONJ_TAC THENL [
   (USE_THEN "ALGCONCL" (fun alg ->
 USE_THEN "DREL" (fun drel ->
 USE_THEN "CFBITPOS" (fun cfb ->
   REWRITE_TAC[ARITH_RULE `64 * 1 = 64`;
               ARITH_RULE `18446744073709551616 = 2 EXP 64`;
               WORD_ADD_0; cfb; SYM drel] THEN
   (fun g ->
      let (_,w) = g in
      let (l,r) = dest_eq w in
      let (al,ar) = dest_eq (concl alg) in
      Printf.printf "CLOSE_CHK: LHS_EQ=%b RHS_EQ=%b\nL: %s\nA: %s\n%!"
        (aconv l al) (aconv r ar) (string_of_term l) (string_of_term al);
      if aconv l al && aconv r ar then ACCEPT_TAC alg g
      else if aconv r ar then
        (try ACCEPT_TAC (TRANS (ARITH_RULE (mk_eq (l,al))) alg) g
         with e -> Printf.printf "CLOSE_FAIL_ARITH: %s\n%!" (Printexc.to_string e); ALL_TAC g)
      else ALL_TAC g)))));
   (X_GEN_TAC `l:num` THEN STRIP_TAC THEN
CMADD_MARK "P_L" THEN
SUBGOAL_THEN `l < @@CMADD_P@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTP" THEN
SUBGOAL_THEN `l < @@CMADD_N@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTN" THEN
SUBGOAL_THEN `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@ \/ nonoverlapping_modulo (2 EXP 64) (@@CMADD_X@@,8 * @@CMADD_N@@) (@@CMADD_Z@@,8 * @@CMADD_P@@)`
  (LABEL_TAC "NOXZ") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
CMADD_MARK "P_NOXZ" THEN
SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) s14 =
              read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@`
  (LABEL_TAC "MEMR") THENL
 [ (ASM_CASES_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` THENL
     [ SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
          EXISTS_TAC `@@CMADD_P@@:num` THEN
          REPEAT CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                    ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
       SUBGOAL_THEN `nonoverlapping_modulo (2 EXP 64) (@@CMADD_Z@@,8 * @@CMADD_P@@) (@@CMADD_X@@,8 * @@CMADD_N@@)`
         (LABEL_TAC "NOMOD") THENL
        [ USE_THEN "NOXZ" DISJ_CASES_TAC THENL
           [ CMADD_CONTR_EQ_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` ;
             REWRITE_TAC[NONOVERLAPPING_MODULO_SYM] THEN FIRST_ASSUM ACCEPT_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word 0)):int64,8)
                                    ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`]
            (ISPECL [`@@CMADD_Z@@:num`; `@@CMADD_X@@:num`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`; `0:num`; `l:num`]
              CMADD_LIMBS_NONOVERLAPPING_CROSS)) THEN
          REPEAT CONJ_TAC THENL
           [ USE_THEN "NOMOD" ACCEPT_TAC ;
             SIMPLE_ARITH_TAC ;
             SIMPLE_ARITH_TAC ] ;
          ALL_TAC ]
     ]) THEN CMADD_FLIP_WRITES_TAC ;
   ALL_TAC ] THEN
CMADD_MARK "P_MEMR" THEN
SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) s14) =
              val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@)`
  (LABEL_TAC "MEMEQ") THENL
 [ USE_THEN "MEMR" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
CMADD_MARK "P_MEMEQ" THEN
SUBGOAL_THEN `bigdigit @@CMADD_A@@ l =
  val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_SRC_X_S@@)`
  (LABEL_TAC "SRCL7") THENL
 [ MATCH_MP_TAC (ISPECL [`word @@CMADD_X@@:int64`; `@@CMADD_N@@:num`; `l:num`; `@@CMADD_A@@:num`; `@@CMADD_SRC_X_S@@:x86state`]
     CMADD_BIGDIGIT_BYTES64) THEN
   CONJ_TAC THENL [ USE_THEN "SRCB" ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
   ALL_TAC ] THEN
CMADD_MARK "P_SRCL7" THEN
USE_THEN "MEMEQ" (fun me -> USE_THEN "SRCL7" (fun sl ->
  ACCEPT_TAC (TRANS me (SYM sl)))))
 ]
)
)
  ]) g
 with e -> (print_string ("CMADD_PINIT_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
 CMADD_MARK "SB_1" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` (LABEL_TAC "BND_KP") THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_4" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` (LABEL_TAC "BND_KN") THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_7" THEN
 SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_12" THEN
 SUBGOAL_THEN `0 < @@CMADD_P@@` (LABEL_TAC "BND_0P") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_14" THEN
 SUBGOAL_THEN `0 < MIN @@CMADD_P@@ @@CMADD_N@@` (LABEL_TAC "BND_0K") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_16" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1) < 2 EXP 64` (LABEL_TAC "BND_J64") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_18" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1) < MIN @@CMADD_P@@ @@CMADD_N@@` (LABEL_TAC "J_LT_K") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_20" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1) < @@CMADD_P@@` (LABEL_TAC "J_LT_P") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_22" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1) < @@CMADD_N@@` (LABEL_TAC "J_LT_N") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_24" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1) + 1 = MIN @@CMADD_P@@ @@CMADD_N@@ - i` (LABEL_TAC "J_SUC") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 @@CMADD_BODY_STEPS@@ THEN
 CMADD_MARK "STEPS" THEN
 CMADD_MARK "SB_30" THEN
 SUBGOAL_THEN `val (word (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):int64) = MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)` (LABEL_TAC "VALJ") THENL
  [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
 USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
 @@CMADD_BODY_NORM@@CMADD_LABEL_SUFFIX_TAC "SUFF" THEN
 CMADD_MARK "NORMALIZED" THEN
 CMADD_MARK "SB_36" THEN
 SUBGOAL_THEN `read RIP @@CMADD_BODY_FINAL_S@@ = word (pc + @@CMADD_TEST_DEC@@)` (LABEL_TAC "RIP10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_38" THEN
 SUBGOAL_THEN `read RCX @@CMADD_BODY_FINAL_S@@ = word_sub (word (i + 1)) (word 1)` (LABEL_TAC "RCX10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_40" THEN
 SUBGOAL_THEN `read RDI @@CMADD_BODY_FINAL_S@@ = word (@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@)` (LABEL_TAC "RDI10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_42" THEN
 SUBGOAL_THEN `read RSI @@CMADD_BODY_FINAL_S@@ = word @@CMADD_Z@@` (LABEL_TAC "RSI10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_44" THEN
 SUBGOAL_THEN `read R8 @@CMADD_BODY_FINAL_S@@ = word @@CMADD_X@@` (LABEL_TAC "R8_10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_46" THEN
 SUBGOAL_THEN `read R9 @@CMADD_BODY_FINAL_S@@ = word @@CMADD_C@@` (LABEL_TAC "R9_10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_48" THEN
 SUBGOAL_THEN `read @@CMADD_I@@ @@CMADD_BODY_FINAL_S@@ = word_add (word (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) (word 1)` (LABEL_TAC "R10W") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_50" THEN
 SUBGOAL_THEN `read ZF @@CMADD_BODY_FINAL_S@@ <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_52" THEN
 SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "BND_I64") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_54" THEN
 SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
  [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
 CMADD_MARK "SB_57" THEN
 SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_59" THEN
 SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_61" THEN
 SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
  [ ASM_SIMP_TAC[CMADD_WORD_SUB_WORD] ; ALL_TAC ] THEN
 CMADD_MARK "SB_64" THEN
 SUBGOAL_THEN `word_add (word (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):int64) (word 1) = word (MIN @@CMADD_P@@ @@CMADD_N@@ - i)` (LABEL_TAC "WADD1") THENL
  [ REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
    USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_69" THEN
 SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
  [ USE_THEN "VALI" (fun vi ->
      ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_74" THEN
 SUBGOAL_THEN `read ZF @@CMADD_BODY_FINAL_S@@ <=> read RCX @@CMADD_BODY_FINAL_S@@ = word 0` (LABEL_TAC "ZFEQ") THENL
  [ USE_THEN "ZF10" (fun zf ->
    USE_THEN "RCX10" (fun rc ->
    USE_THEN "WSUB1" (fun ws ->
    USE_THEN "VALI" (fun vi ->
    USE_THEN "WL0" (fun wl ->
      let zf' = REWRITE_RULE[ws; vi] zf in
      let rc' = REWRITE_RULE[ws] rc in
      let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
      ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_86" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_STORE_IN@@) = bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))` (LABEL_TAC "SRC0") THENL
  [ USE_THEN "SUFF" (fun suff ->
      MATCH_MP_TAC (SPEC `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):num` suff) THEN
      CONJ_TAC THENL
       [ MATCH_ACCEPT_TAC (ISPEC `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):num` LE_REFL) ;
         USE_THEN "J_LT_K" ACCEPT_TAC ]) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_94" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_STORE_IN@@ = read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@` (LABEL_TAC "AX20") THENL
  [ CMADD_FLIP_WRITES_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_97" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@) = bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))` (LABEL_TAC "SRCJ") THENL
  [ USE_THEN "AX20" (fun e -> USE_THEN "SRC0" (fun s0e ->
      ACCEPT_TAC (TRANS (AP_TERM `val:int64->num` (SYM e)) s0e))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_101" THEN
 SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0 +
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) =
   @@CMADD_D@@ + @@CMADD_C@@ * nsum {l | l < (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit @@CMADD_A@@ l)`
   (LABEL_TAC "INV0") THENL [ REWRITE_TAC[CMADD_BIGNUM_NSUM] THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_106" THEN
 SUBGOAL_THEN `val (read RAX @@CMADD_BODY_ADD_IN@@) + 2 EXP 64 * val (read RDX @@CMADD_BODY_SUB_IN@@) = @@CMADD_C@@ * bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let rd = eq `read RDX @@CMADD_BODY_SUB_IN@@ = word_zx (word_ushr (word (val (read RAX @@CMADD_BODY_MUL_IN@@) * val (read R9 @@CMADD_BODY_MUL_IN@@)):int128) 64):int64` in
      let ra = eq `read RAX @@CMADD_BODY_ADD_IN@@ = word_zx (word (val (read RAX @@CMADD_BODY_MUL_IN@@) * val (read R9 @@CMADD_BODY_MUL_IN@@)):int128):int64` in
      let r9 = eq `read R9 @@CMADD_BODY_MUL_IN@@ = word @@CMADD_C@@` in
      let rax3 = eq `read RAX @@CMADD_BODY_MUL_IN@@ = read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@` in
      let vc = eq `val (word @@CMADD_C@@:int64) = @@CMADD_C@@` in
      let src = eq `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@) = bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))` in
      let th = ISPECL [`read RAX @@CMADD_BODY_MUL_IN@@`; `read R9 @@CMADD_BODY_MUL_IN@@`] ACCUMULATE_MUL in
      let th = CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th in
      let th = CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) th in
      let th = REWRITE_RULE[SYM rd; SYM ra; r9; rax3; vc; src] th in
      ACCEPT_TAC th g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_124" THEN
 SUBGOAL_THEN `val (read RDX @@CMADD_BODY_SUB_IN@@) + 1 < 2 EXP 64` (LABEL_TAC "HBOUND") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `val (read RDX @@CMADD_BODY_SUB_IN@@)`; `val (read RAX @@CMADD_BODY_ADD_IN@@)`;
       `@@CMADD_C@@:num`; `bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       (USE_THEN "SRCJ" (fun src ->
          ACCEPT_TAC (REWRITE_RULE[src] (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@` VAL_BOUND_64)))) ;
       USE_THEN "MULREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_135" THEN
 SUBGOAL_THEN `(bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0))) <= 1` (LABEL_TAC "B1LE1") THENL
  [ REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_138" THEN
 SUBGOAL_THEN `val (read RDX @@CMADD_BODY_SUB_IN@@) + (bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0))) < 2 EXP 64` (LABEL_TAC "HSUM") THENL
  [ MATCH_MP_TAC (ARITH_RULE `!h b B:num. h + 1 < B /\ b <= 1 ==> h + b < B`) THEN
    CONJ_TAC THENL [ USE_THEN "HBOUND" ACCEPT_TAC ; USE_THEN "B1LE1" ACCEPT_TAC ] ; ALL_TAC ] THEN
 CMADD_MARK "SB_142" THEN
 @@CMADD_BODY_SUB_REL_PREP@@SUBGOAL_THEN `val (read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@) = val (read RDX @@CMADD_BODY_SUB_IN@@) + (bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0)))` (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let e1 = eq `read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@ = read RDX @@CMADD_BODY_MOVH_IN@@` in
      let e2 = eq `read RDX @@CMADD_BODY_MOVH_IN@@ = word_sub (read RDX @@CMADD_BODY_SUB_IN@@) (read @@CMADD_R@@ @@CMADD_BODY_SUB_IN@@)` in
      let e3 = eq `read @@CMADD_R@@ @@CMADD_BODY_SUB_IN@@ = word_neg ((word (bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0)))):int64)` in
      let ew = TRANS e1 (REWRITE_RULE[e3] e2) in
      let hb = eq `val (read RDX @@CMADD_BODY_SUB_IN@@) + (bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0))) < 2 EXP 64` in
      let sv = MATCH_MP (ISPECL [`read RDX @@CMADD_BODY_SUB_IN@@:int64`; `(2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0)):bool`] CMADD_SUB_NEG_BITVAL) hb in
      ACCEPT_TAC (TRANS (AP_TERM `val:int64->num` ew) sv) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_155" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_STORE_OUT@@ = word_add (read RAX @@CMADD_BODY_ADD_IN@@) (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)`
   (LABEL_TAC "STORE7") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let mem7 = eq `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_STORE_OUT@@ =
        word_add
         (word_zx (word (val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@) * @@CMADD_C@@):int128):int64)
         (word_add (word_add (read @@CMADD_H@@ s0) (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0))
                   (word (bitval (read CF s0))))` in
      let rax5 = eq `read RAX @@CMADD_BODY_ADD_IN@@ = word_zx (word (val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@) * @@CMADD_C@@):int128):int64` in
      let r115 = eq `read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@ = word_add (word_add (read @@CMADD_H@@ s0) (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0)) (word (bitval (read CF s0)))` in
      ACCEPT_TAC (REWRITE_RULE[SYM rax5; SYM r115] mem7) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_170" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@ = read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_STORE_OUT@@` (LABEL_TAC "MEM710") THENL
  [ CMADD_FLIP_WRITES_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_173" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@) = val (word_add (read RAX @@CMADD_BODY_ADD_IN@@) (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@))`
   (LABEL_TAC "NDEF") THENL
  [ USE_THEN "MEM710" (fun m -> USE_THEN "STORE7" (fun st ->
      ACCEPT_TAC (AP_TERM `val:int64->num` (TRANS m st)))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_178" THEN
 SUBGOAL_THEN `val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@) =
   2 EXP 64 * (bitval (2 EXP 64 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@))) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@)` (LABEL_TAC "ADDACC") THENL
  [ USE_THEN "NDEF" (fun nd ->
      ACCEPT_TAC (REWRITE_RULE[SYM nd] (ISPECL [`read RAX @@CMADD_BODY_ADD_IN@@`; `read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@`] ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_184" THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) +
   bitval (read CF s0) = 2 EXP 64 * (bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0))) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)` (LABEL_TAC "ADC") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let r115 = eq `read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@ = word_add (word_add (read @@CMADD_H@@ s0) (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0)) (word (bitval (read CF s0)))` in
      let th = REWRITE_RULE[VAL_WORD_BITVAL; SYM r115]
          (ISPECL [`read CF s0`; `read @@CMADD_H@@ s0`; `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0`] ACCUMULATE_ADC) in
      ACCEPT_TAC th g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_195" THEN
 SUBGOAL_THEN `bitval (read CF @@CMADD_BODY_FINAL_S@@) = (bitval (2 EXP 64 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)))` (LABEL_TAC "CF10BIT") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let cf = eq `read CF @@CMADD_BODY_FINAL_S@@ <=> 18446744073709551616 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)` in
      let cf' = REWRITE_RULE[ARITH_RULE `18446744073709551616 = 2 EXP 64`] cf in
      ACCEPT_TAC (BETA_RULE (AP_TERM `\b:bool. bitval b` cf')) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_204" THEN
 SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0 =
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + (bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`
   (LABEL_TAC "B0SPLIT") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):num`; `s0:x86state`]
      CMADD_BIGNUM_SPLIT_LIMB) THEN
    USE_THEN "J_LT_P" ACCEPT_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_211" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + (bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`
   (LABEL_TAC "PREDEC") THENL
  [ USE_THEN "B0SPLIT" (fun b0 ->
      ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_217" THEN
 SUBGOAL_THEN `!j:num. j < @@CMADD_P@@ /\ ~(j = (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) ==>
   read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) @@CMADD_BODY_FINAL_S@@ =
   read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0`
   (LABEL_TAC "OTHER") THENL
  [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
    CMADD_MARK "SB_223" THEN
    SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))))):int64,8)
                                 ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)`
      ASSUME_TAC THENL
     [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
       EXISTS_TAC `@@CMADD_P@@:num` THEN
       REPEAT CONJ_TAC THENL
        [ USE_THEN "BND_8P" ACCEPT_TAC ;
          USE_THEN "J_LT_P" ACCEPT_TAC ;
          FIRST_ASSUM ACCEPT_TAC ;
          SIMPLE_ARITH_TAC ] ;
       ALL_TAC ] THEN
    CMADD_FLIP_WRITES_TAC ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_237" THEN
 SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) @@CMADD_BODY_FINAL_S@@ =
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@) + (bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`
   (LABEL_TAC "FRAME") THENL
  [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):num`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@)`;
       `s0:x86state`; `@@CMADD_BODY_FINAL_S@@:x86state`; `(bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
    REPEAT CONJ_TAC THENL
     [ USE_THEN "J_LT_P" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@` VAL_BOUND_64) ;
       MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@` WORD_VAL)) ;
       USE_THEN "OTHER" ACCEPT_TAC ;
       USE_THEN "PREDEC" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_251" THEN
 SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) @@CMADD_BODY_FINAL_S@@ =
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@) + (bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`
   (LABEL_TAC "POSTMEM") THENL
  [ USE_THEN "FRAME" (fun fr ->
      ACCEPT_TAC (REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES] fr)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_257" THEN
 SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ - i = SUC (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))` (LABEL_TAC "KI_SUC") THENL
  [ REWRITE_TAC[ADD1] THEN USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (SYM e)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_260" THEN
 SUBGOAL_THEN `nsum {j | j < MIN @@CMADD_P@@ @@CMADD_N@@ - i} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) =
   nsum {l | l < (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit @@CMADD_A@@ l) +
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))` (LABEL_TAC "PJ1") THENL
  [ USE_THEN "KI_SUC" (fun e ->
      REWRITE_TAC[e; NSUM_CLAUSES_NUMSEG_LT] THEN REFL_TAC) ; ALL_TAC ] THEN
 CMADD_MARK "SB_266" THEN
 SUBGOAL_THEN `2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - i)) = 2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
  [ USE_THEN "J_SUC" (fun e ->
      REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
      REFL_TAC) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_272" THEN
 SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) @@CMADD_BODY_FINAL_S@@ +
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - i)) * (val (read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@) + (bitval (2 EXP 64 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)))) =
   @@CMADD_D@@ + @@CMADD_C@@ * nsum {j | j < MIN @@CMADD_P@@ @@CMADD_N@@ - i} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)`
   (LABEL_TAC "ALG") THENL
  [ MATCH_MP_TAC (ISPECL [
       `2 EXP 64`;
       `2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))`;
       `2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - i))`;
       `val (read @@CMADD_H@@ s0)`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0)`;
       `bitval (read CF s0)`;
       `(bitval (2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0)))`;
       `val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)`;
       `val (read RAX @@CMADD_BODY_ADD_IN@@)`;
       `val (read RDX @@CMADD_BODY_SUB_IN@@)`;
       `@@CMADD_C@@:num`;
       `bigdigit @@CMADD_A@@ (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))`;
       `(bitval (2 EXP 64 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)))`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_FINAL_S@@)`;
       `val (read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@)`;
       `@@CMADD_D@@:num`;
       `nsum {l | l < (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit @@CMADD_A@@ l)`;
       `nsum {j | j < MIN @@CMADD_P@@ @@CMADD_N@@ - i} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0`;
       `(bignum_from_memory (word @@CMADD_Z@@,(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))) s0 + 2 EXP (64 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) + 1)) s0)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) @@CMADD_BODY_FINAL_S@@`] CMADD_PRES_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "QBP" ACCEPT_TAC ;
       USE_THEN "ADC" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "ADDACC" ACCEPT_TAC ;
       USE_THEN "R11VAL" ACCEPT_TAC ;
       USE_THEN "PJ1" ACCEPT_TAC ;
       USE_THEN "B0SPLIT" ACCEPT_TAC ;
       USE_THEN "POSTMEM" ACCEPT_TAC ;
       USE_THEN "INV0" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_311" THEN
 SUBGOAL_THEN `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) @@CMADD_BODY_FINAL_S@@ +
   2 EXP (64 * (MIN @@CMADD_P@@ @@CMADD_N@@ - i)) * (val (read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@) + bitval (read CF @@CMADD_BODY_FINAL_S@@)) =
   @@CMADD_D@@ + @@CMADD_C@@ * nsum {j | j < MIN @@CMADD_P@@ @@CMADD_N@@ - i} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j)`
   (LABEL_TAC "POSTINV") THENL
  [ USE_THEN "ALG" (fun alg -> USE_THEN "CF10BIT" (fun cf ->
      ACCEPT_TAC (REWRITE_RULE[SYM cf] alg))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_318" THEN
 SUBGOAL_THEN `!l:num. (MIN @@CMADD_P@@ @@CMADD_N@@ - i) <= l /\ l < MIN @@CMADD_P@@ @@CMADD_N@@ ==>
   val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_FINAL_S@@) = bigdigit @@CMADD_A@@ l`
   (LABEL_TAC "OUTSUFF") THENL
  [ X_GEN_TAC `l:num` THEN STRIP_TAC THEN
    CMADD_MARK "SB_323" THEN
    SUBGOAL_THEN `l < @@CMADD_P@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_325" THEN
    SUBGOAL_THEN `l < @@CMADD_N@@` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_327" THEN
    SUBGOAL_THEN `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)) <= l` (LABEL_TAC "JLEL") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_329" THEN
    SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_STORE_IN@@) = bigdigit @@CMADD_A@@ l`
      (LABEL_TAC "SRCL0") THENL
     [ USE_THEN "SUFF" (fun suff ->
         MATCH_MP_TAC (SPEC `l:num` suff) THEN
         CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ]) ; ALL_TAC ] THEN
    CMADD_MARK "SB_335" THEN
    SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_FINAL_S@@ =
                  read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_STORE_IN@@`
      (LABEL_TAC "MEML") THENL
     [ SUBGOAL_THEN `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@ \/ nonoverlapping_modulo (2 EXP 64) (@@CMADD_X@@,8 * @@CMADD_N@@) (@@CMADD_Z@@,8 * @@CMADD_P@@)`
         (LABEL_TAC "NOXZ2") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
       (ASM_CASES_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` THENL
         [ SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))))):int64,8)
                                      ((word_add (word @@CMADD_Z@@) (word (8 * l))):int64,8)`
             ASSUME_TAC THENL
            [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
              EXISTS_TAC `@@CMADD_P@@:num` THEN
              REPEAT CONJ_TAC THENL
               [ USE_THEN "BND_8P" ACCEPT_TAC ;
                 USE_THEN "J_LT_P" ACCEPT_TAC ;
                 FIRST_ASSUM ACCEPT_TAC ;
                 SIMPLE_ARITH_TAC ] ;
              ALL_TAC ] THEN
            CMADD_MARK "SB_353" THEN
            SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))))):int64,8)
                                         ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
              ASSUME_TAC THENL
             [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
           CMADD_MARK "SB_358" THEN
           SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1))))):int64,8)
                                        ((word_add (word @@CMADD_X@@) (word (8 * l))):int64,8)`
             ASSUME_TAC THENL
            [ REWRITE_TAC[NONOVERLAPPING_SYM] THEN
              MATCH_MP_TAC (ISPECL [`@@CMADD_X@@:num`; `@@CMADD_Z@@:num`; `@@CMADD_N@@:num`; `@@CMADD_P@@:num`; `l:num`; `(MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)):num`]
                CMADD_LIMBS_NONOVERLAPPING_CROSS) THEN
              REPEAT CONJ_TAC THENL
               [ USE_THEN "NOXZ2" DISJ_CASES_TAC THENL
                   [ CMADD_CONTR_EQ_TAC `(word @@CMADD_X@@:int64) = word @@CMADD_Z@@` ; FIRST_ASSUM ACCEPT_TAC ] ;
                 SIMPLE_ARITH_TAC ;
                 USE_THEN "J_LT_P" ACCEPT_TAC ] ;
              ALL_TAC ]
         ]) THEN CMADD_FLIP_WRITES_TAC ;
       ALL_TAC ] THEN
    CMADD_MARK "SB_373" THEN
    SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_FINAL_S@@) =
                  val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * l)))) @@CMADD_BODY_STORE_IN@@)`
      (LABEL_TAC "MEMLV") THENL
     [ USE_THEN "MEML" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
    USE_THEN "MEMLV" (fun me -> USE_THEN "SRCL0" (fun sl ->
      ACCEPT_TAC (TRANS me sl))) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read @@CMADD_H@@ @@CMADD_BODY_FINAL_S@@) + bitval (read CF @@CMADD_BODY_FINAL_S@@) < 2 EXP 64` (LABEL_TAC "RNEWBND") THENL
  [ USE_THEN "R11VAL" (fun rv -> USE_THEN "CF10BIT" (fun cf -> REWRITE_TAC[rv; cf])) THEN
    MATCH_MP_TAC (ISPECL [
      `2 EXP 64`;
      `val (read @@CMADD_H@@ s0)`;
      `bitval (read CF s0)`;
      `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0)`;
      `val (read RDX @@CMADD_BODY_SUB_IN@@)`;
      `val (read RAX @@CMADD_BODY_ADD_IN@@)`;
      `@@CMADD_C@@:num`;
      `val (read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@)`;
      `val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@)`;
      `(2 EXP 64 <= val (read @@CMADD_H@@ s0) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0) + bitval (read CF s0))`;
      `(2 EXP 64 <= val (read RAX @@CMADD_BODY_ADD_IN@@) + val (read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@))`] CMADD_SNEXT_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) s0` VAL_BOUND_64) ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_X@@) (word (8 * (MIN @@CMADD_P@@ @@CMADD_N@@ - (i + 1)))))) @@CMADD_BODY_SRC_X@@` VAL_BOUND_64) ;
       USE_THEN "HBOUND" ACCEPT_TAC ;
       USE_THEN "MULREL" (fun mr -> USE_THEN "SRCJ" (fun src ->
         ACCEPT_TAC (REWRITE_RULE[SYM src] mr))) ;
       REFL_TAC ;
       USE_THEN "ADC" (fun adc -> ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) (SYM adc))) ;
       MATCH_ACCEPT_TAC (ISPEC `read @@CMADD_H@@ @@CMADD_BODY_ADD_IN@@` VAL_BOUND_64) ;
       REFL_TAC ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 CMADD_DISCARD_OLD_STATES_TAC THEN
 REMOVE_THEN "QBP" (K ALL_TAC) THEN
 REMOVE_THEN "PJ1" (K ALL_TAC) THEN
 REMOVE_THEN "KI_SUC" (K ALL_TAC) THEN
 REMOVE_THEN "POSTINV" (fun pth ->
   ASSUME_TAC (REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES] pth)) THEN
 ASM_REWRITE_TAC[] THEN
 CMADD_MARK "PRES_FINAL"
)

 g with e -> (print_string ("CMADD_PRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC @@CMADD_EXEC@@ (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_PBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (
  ASM_CASES_TAC `@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@ = 0` THENL
   [ (fun g -> try (
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[SUB_0; SUB_REFL] THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R0_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_N@@)` (LABEL_TAC "BND_A") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 < 2 EXP (64 * @@CMADD_P@@)` (LABEL_TAC "BND_MEM") THENL
   [ MP_TAC (ISPECL [`@@CMADD_P@@:num`; `word @@CMADD_Z@@:int64`; `s0:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < @@CMADD_P@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@ MOD (2 EXP (64 * @@CMADD_P@@))` (LABEL_TAC "NSUM") THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`@@CMADD_A@@:num`; `@@CMADD_P@@:num`] BIGDIGITSUM_WORKS_GEN) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_P@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * (@@CMADD_A@@ MOD 2 EXP (64 * @@CMADD_P@@))` (LABEL_TAC "INV0M") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R0_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s1" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S3" THEN
  SUBGOAL_THEN `read ZF s3` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[WORD_AND_REFL; VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S5" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[] THEN
  CMADD_MARK "R0_FINAL" THEN
  CMADD_PRINT_GOAL "R0_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R0_LOW_START" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`@@CMADD_P@@:num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
       `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
       `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`] CMADD_ROUTE0_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0M" ACCEPT_TAC ] THEN
     CMADD_MARK "R0_LOW_DONE" ;
     DISCH_TAC THEN
     CMADD_MARK "R0_HIGH_START" THEN
     SUBGOAL_THEN `@@CMADD_P@@ = @@CMADD_N@@:num` (LABEL_TAC "PEQ") THENL
      [ MATCH_MP_TAC (ARITH_RULE `!m n:num. m <= n /\ n <= m ==> m = n`) THEN
        CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CMADD_MARK "R0_H2" THEN
     SUBGOAL_THEN `@@CMADD_A@@ < 2 EXP (64 * @@CMADD_P@@)` (LABEL_TAC "BND_AP") THENL
      [ USE_THEN "PEQ" (fun peq -> USE_THEN "BND_A" (fun ba ->
          ACCEPT_TAC (REWRITE_RULE[SYM peq] ba))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H3" THEN
     SUBGOAL_THEN `nsum {j:num | j < @@CMADD_P@@} (\j. 2 EXP (64*j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
      [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN USE_THEN "BND_AP" ACCEPT_TAC ; ALL_TAC ] THEN
     CMADD_MARK "R0_H4" THEN
     SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_P@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
      [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H5" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * @@CMADD_P@@)) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`@@CMADD_P@@:num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
          `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
          `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0A" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     USE_THEN "HIGHDIV" (fun hd -> REWRITE_TAC[hd]) THEN
     CMADD_MARK "R0_H1" THEN
     MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN
     USE_THEN "BND_CARRY" ACCEPT_TAC THEN
     CMADD_MARK "R0_HIGH_DONE" ]
) g with e -> (Printf.printf "CMADD_R0_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ;
     ASM_CASES_TAC `@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@ = 1` THENL
      [ (fun g -> try (
  CMADD_MARK "R1_START" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P2" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_N@@` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_P3" THEN
  SUBGOAL_THEN `@@CMADD_P@@ = @@CMADD_N@@ + 1` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P4" THEN
  REWRITE_TAC[SUB_0; SUB_REFL; ARITH_RULE `!n:num. (n + 1) - n = 1`;
              ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_P5" THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  CMADD_MARK "R1_P6" THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R1_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * (@@CMADD_N@@ + 1) < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `(@@CMADD_N@@ + 1):num`] @@CMADD_NO_BOUND@@) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R1_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s1" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_1; VAL_WORD_0; ARITH_RULE `~(1 = 0)`] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S4" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_REGS THEN
  CMADD_MARK "R1_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0)))) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5) = val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0` in
      let y = `(word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_ADDREL" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s6" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s7" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s8" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S8" THEN
  SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1") THENL
   [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s9" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S9" THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s10" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s11" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S11" THEN
  SUBGOAL_THEN `@@CMADD_N@@ < @@CMADD_N@@ + 1` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s0 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `(@@CMADD_N@@ + 1):num`; `@@CMADD_N@@:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < @@CMADD_N@@ + 1 /\ ~(j = @@CMADD_N@@) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@))):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `(@@CMADD_N@@ + 1):num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `(@@CMADD_N@@ + 1):num`; `@@CMADD_N@@:num`;
        `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (@@CMADD_N@@ + 1)) = 2 EXP (64 * @@CMADD_N@@) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (@@CMADD_N@@ + 1) = 64 * @@CMADD_N@@ + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R1_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) =
    val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R1_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0)) +
    2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R1_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * @@CMADD_N@@)`; `2 EXP (64 * (@@CMADD_N@@ + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0)`; `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0`;
       `bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), (@@CMADD_N@@ + 1) - (@@CMADD_N@@ + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `bitval (read CF s9)`; `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 < 2 EXP (64 * (@@CMADD_N@@ + 1))` (LABEL_TAC "BND_MEM9") THENL
   [ MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `word @@CMADD_Z@@:int64`; `s9:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s9 = read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5` (LABEL_TAC "MEM95") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5 < 2 EXP (64 * (@@CMADD_N@@ + 1))` (LABEL_TAC "BND_MEM5") THENL
   [ USE_THEN "BND_MEM9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV5") THENL
   [ USE_THEN "INV9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_FINAL" THEN
  CMADD_PRINT_GOAL "R1_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R1_LOW" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
       `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5`;
       `bitval (read CF s9)`] CMADD_FINAL_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
     CMADD_MARK "R1_HIGH" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * (@@CMADD_N@@ + 1))) = bitval (read CF s9)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`(@@CMADD_N@@ + 1):num`; `@@CMADD_D@@:num`; `@@CMADD_C@@:num`; `@@CMADD_A@@:num`;
          `read (memory :> bytes (word @@CMADD_Z@@,8 * (@@CMADD_N@@ + 1))) s5`;
          `bitval (read CF s9)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     CMADD_MARK "R1_HIGHDIV" THEN
     ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0; ARITH_RULE `2 EXP 64 = 18446744073709551616`] ]
) g with e -> (Printf.printf "CMADD_R1_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ;
        SUBGOAL_THEN `2 <= @@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
 ENSURES_WHILE_PADOWN_TAC `(@@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@) - 1` `0` `pc + 0x@@CMADD_TAIL_HEAD@@` `pc + 0x@@CMADD_TAIL_TEST@@` `\i s. (read RDI s = word i /\ read @@CMADD_I@@ s = word (@@CMADD_P@@ - i) /\ read RSI s = word @@CMADD_Z@@ /\ read R8 s = word @@CMADD_X@@ /\ read R9 s = word @@CMADD_C@@ /\ bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s + 2 EXP (64 * (@@CMADD_P@@ - i)) * bitval (read CF s) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@ /\ read @@CMADD_H@@ s = word 0) /\ (read ZF s <=> (read RDI s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try (
  CMADD_MARK "R2_START" THEN
  SUBGOAL_THEN `2 <= @@CMADD_P@@ - MIN @@CMADD_P@@ @@CMADD_N@@` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_N@@` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P1" THEN
  SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_N@@` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ = @@CMADD_P@@` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_P2" THEN
  SUBGOAL_THEN `@@CMADD_P@@ - (@@CMADD_P@@ - @@CMADD_N@@ - 1) = @@CMADD_N@@ + 1` (LABEL_TAC "ARITH_P") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 <= @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "LE2") THENL [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "LE1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= @@CMADD_P@@ - @@CMADD_N@@ - 1` (LABEL_TAC "LE1_SUB") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P3" THEN
  REWRITE_TAC[SUB_0] THEN
  CMADD_MARK "R2_P4" THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  CMADD_MARK "R2_P5" THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R2_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[@@CMADD_M1_ZF_SIM@@] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < @@CMADD_N@@} (\j. 2 EXP (64 * j) * bigdigit @@CMADD_A@@ j) = @@CMADD_A@@` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `@@CMADD_P@@ - @@CMADD_N@@ < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (@@CMADD_P@@ - @@CMADD_N@@):int64) = @@CMADD_P@@ - @@CMADD_N@@` (LABEL_TAC "VAL_PN") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R2_PRE" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s1" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s2" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S2" THEN
  SUBGOAL_THEN `val (read @@CMADD_H@@ s2) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s2 = word (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read @@CMADD_H@@ s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s3" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_0] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE2 THEN USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s4" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S4" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s5" CMADD_REGS THEN
  CMADD_MARK "R2_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0)))) = val (read @@CMADD_H@@ s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s5) = val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0` in
      let y = `(word_add (read @@CMADD_H@@ s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_ADDREL" THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s6" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s7" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s8" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S8" THEN
  SUBGOAL_THEN `word_sub (word (@@CMADD_P@@ - @@CMADD_N@@):int64) (word 1) = word (@@CMADD_P@@ - @@CMADD_N@@ - 1)` (LABEL_TAC "WSUB_R") THENL
   [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN USE_THEN "LE1" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `@@CMADD_P@@ - @@CMADD_N@@ - 1 < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (@@CMADD_P@@ - @@CMADD_N@@ - 1):int64) = @@CMADD_P@@ - @@CMADD_N@@ - 1` (LABEL_TAC "VAL_SUB_R") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE1 THEN USE_THEN "LE1_SUB" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(@@CMADD_P@@ - @@CMADD_N@@ <= 1)` (fun th -> ASSUME_TAC (EQF_INTRO th)) THENL
   [ MATCH_MP_TAC (ARITH_RULE `!x:num. 2 <= x ==> ~(x <= 1)`) THEN
     USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC @@CMADD_EXEC@@ "s9" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S9" THEN
  SUBGOAL_THEN `read @@CMADD_H@@ s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  CMADD_MARK "R2_R11" THEN
  SUBGOAL_THEN `word_add (word @@CMADD_N@@:int64) (word 1) = word (@@CMADD_N@@ + 1)` (LABEL_TAC "WADD_R") THENL
   [ REWRITE_TAC[CMADD_WORD_ADD_WORD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_WADD" THEN
  SUBGOAL_THEN `@@CMADD_N@@ < @@CMADD_P@@` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_JLT" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < @@CMADD_P@@ /\ ~(j = @@CMADD_N@@) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@))):int64,8)
                                  ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `@@CMADD_P@@:num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           USE_THEN "JLT" ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s9 =
    2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `@@CMADD_N@@:num`;
        `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (@@CMADD_N@@ + 1)) = 2 EXP (64 * @@CMADD_N@@) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (@@CMADD_N@@ + 1) = 64 * @@CMADD_N@@ + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9) =
    val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) + (val (read @@CMADD_H@@ s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R2_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * @@CMADD_N@@) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0) +
    (bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0 +
     2 EXP (64 * (@@CMADD_N@@ + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0)) +
    2 EXP (64 * @@CMADD_N@@) * (val (read @@CMADD_H@@ s0) + bitval (read CF s0)) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s9 + 2 EXP (64 * (@@CMADD_N@@ + 1)) * bitval (read CF s9) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R2_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * @@CMADD_N@@)`; `2 EXP (64 * (@@CMADD_N@@ + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s0)`; `val (read @@CMADD_H@@ s0) + bitval (read CF s0)`;
       `bignum_from_memory (word @@CMADD_Z@@,@@CMADD_N@@) s0`;
       `bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_N@@ + 1))), @@CMADD_P@@ - (@@CMADD_N@@ + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * @@CMADD_N@@)))) s9)`; `bitval (read CF s9)`; `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  CMADD_MARK "R2_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0] THEN
  CMADD_MARK "R2_FINAL" THEN
  CMADD_PRINT_GOAL "R2_GOAL" THEN
  ASM_REWRITE_TAC[CMADD_WORD_ADD_WORD]
) g with e -> (Printf.printf "CMADD_R2_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
   SUBGOAL_THEN `MIN @@CMADD_P@@ @@CMADD_N@@ <= @@CMADD_P@@` (LABEL_TAC "K_LE_P") THENL
    [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `8 * @@CMADD_P@@ < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
    [ MATCH_MP_TAC (ISPECL [`pc:num`; `@@CMADD_Z@@:num`; `@@CMADD_P@@:num`] @@CMADD_NO_BOUND@@) THEN
      REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `@@CMADD_P@@ - (i + 1) < @@CMADD_P@@` (LABEL_TAC "J_LT_P") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `@@CMADD_P@@ - (i + 1) < 2 EXP 64` (LABEL_TAC "J_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "I_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(@@CMADD_P@@ - (i + 1)) + 1 = @@CMADD_P@@ - i` (LABEL_TAC "J_SUC") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--3) THEN
   CMADD_MARK "TAIL_STEPS" THEN
   SUBGOAL_THEN `val (word (@@CMADD_P@@ - (i + 1)):int64) = @@CMADD_P@@ - (i + 1)` (LABEL_TAC "VALJ") THENL
    [ CMADD_CHK "VALJ" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
   SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
    [ CMADD_CHK "VALI" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
    [ CMADD_CHK "WSUB1" (ASM_SIMP_TAC[CMADD_WORD_SUB_WORD]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_add (word (@@CMADD_P@@ - (i + 1)):int64) (word 1) = word (@@CMADD_P@@ - i)` (LABEL_TAC "WADD1") THENL
    [ CMADD_CHK "WADD1" (REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
      USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word_sub (word (i + 1):int64) (word 1)` (LABEL_TAC "RDI3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_I@@ s3 = word_add (word (@@CMADD_P@@ - (i + 1)):int64) (word 1)` (LABEL_TAC "R10_3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
    [ USE_THEN "VALI" (fun vi ->
        ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word i` (LABEL_TAC "RDI3") THENL
    [ USE_THEN "RDI3RAW" (fun r -> USE_THEN "WSUB1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_I@@ s3 = word (@@CMADD_P@@ - i)` (LABEL_TAC "R10_3") THENL
    [ USE_THEN "R10_3RAW" (fun r -> USE_THEN "WADD1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> read RDI s3 = word 0` (LABEL_TAC "ZFEQ") THENL
    [ USE_THEN "ZF3RAW" (fun zf -> USE_THEN "RDI3RAW" (fun rc -> USE_THEN "WSUB1" (fun ws -> USE_THEN "VALI" (fun vi -> USE_THEN "WL0" (fun wl ->
        let zf' = REWRITE_RULE[ws; vi] zf in
        let rc' = REWRITE_RULE[ws] rc in
        let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
        ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
      ALL_TAC ] THEN
   USE_THEN "WSUB1" (fun w1 -> USE_THEN "WADD1" (fun w2 ->
     RULE_ASSUM_TAC(REWRITE_RULE[w1; w2]) THEN
     ASSUME_TAC w1 THEN ASSUME_TAC w2 THEN
     REWRITE_TAC[w1; w2])) THEN
   CMADD_MARK "TAIL_NORM" THEN
   SUBGOAL_THEN `read RIP s3 = word (pc + @@CMADD_TAIL_TEST_DEC@@)` (LABEL_TAC "RIP3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RSI s3 = word @@CMADD_Z@@` (LABEL_TAC "RSI3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R8 s3 = word @@CMADD_X@@` (LABEL_TAC "R8_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R9 s3 = word @@CMADD_C@@` (LABEL_TAC "R9_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read @@CMADD_H@@ s3 = word 0` (LABEL_TAC "R11_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   CMADD_MARK "TAIL_REGS" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 + 2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * bitval (read CF s0) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "INV0") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3 =
     word_add (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0)
              (word (bitval (read CF s0)))` (LABEL_TAC "UPD") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + 0 + bitval (read CF s0)` (LABEL_TAC "CF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + bitval (read CF s0)` (LABEL_TAC "CF3") THENL
    [ USE_THEN "CF3RAW" (fun raw -> ACCEPT_TAC (REWRITE_RULE[ARITH_RULE `!a b:num. a + 0 + b = a + b`] raw)) ; ALL_TAC ] THEN
   SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + bitval (read CF s0) =
     2 EXP 64 * bitval (read CF s3) + val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)` (LABEL_TAC "ADCREL") THENL
    [ USE_THEN "UPD" (fun upd -> USE_THEN "CF3" (fun cf3 ->
        let th = ISPECL [`read CF s0`; `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0`] ACCUMULATE_ADC_0 in
        let th = REWRITE_RULE[VAL_WORD_BITVAL] th in
        let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf3) in
        let upd' = AP_TERM `val:int64->num` upd in
        ACCEPT_TAC (REWRITE_RULE[SYM cfbit; SYM upd'] th))) ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_ARITH" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0 =
     2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0) + (bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)` (LABEL_TAC "PREDEC") THENL
    [ USE_THEN "J_LT_P" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(@@CMADD_P@@ - (i + 1)):num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `!j:num. j < @@CMADD_P@@ /\ ~(j = @@CMADD_P@@ - (i + 1)) ==>
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s3 =
     read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
    [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
      SUBGOAL_THEN `nonoverlapping ((word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1))))):int64,8)
                                   ((word_add (word @@CMADD_Z@@) (word (8 * j))):int64,8)` ASSUME_TAC THENL
       [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
         EXISTS_TAC `@@CMADD_P@@:num` THEN
         REPEAT CONJ_TAC THENL
          [ USE_THEN "BND_8P" ACCEPT_TAC ;
            USE_THEN "J_LT_P" ACCEPT_TAC ;
            FIRST_ASSUM ACCEPT_TAC ;
            SIMPLE_ARITH_TAC ] ;
         ALL_TAC ] THEN
      CMADD_FLIP_WRITES_TAC ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_OTHER" THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3 =
     2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3) + (bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)` (LABEL_TAC "FRAME") THENL
    [ MATCH_MP_TAC (ISPECL [`word @@CMADD_Z@@:int64`; `@@CMADD_P@@:num`; `(@@CMADD_P@@ - (i + 1)):num`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)`;
         `s0:x86state`; `s3:x86state`;
         `(bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
      REPEAT CONJ_TAC THENL
       [ USE_THEN "J_LT_P" ACCEPT_TAC ;
         MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3` VAL_BOUND_64) ;
         MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3` WORD_VAL)) ;
         USE_THEN "OTHER" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_FRAME" THEN
   SUBGOAL_THEN `2 EXP (64 * (@@CMADD_P@@ - i)) = 2 EXP (64 * (@@CMADD_P@@ - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
    [ USE_THEN "J_SUC" (fun e ->
        REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
        REFL_TAC) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3 + 2 EXP (64 * (@@CMADD_P@@ - i)) * bitval (read CF s3) = @@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@` (LABEL_TAC "POSTINV") THENL
    [ MATCH_MP_TAC (ISPECL [
         `2 EXP 64`; `2 EXP (64 * (@@CMADD_P@@ - (i + 1)))`; `2 EXP (64 * (@@CMADD_P@@ - i))`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s0)`;
         `val (read (memory :> bytes64 (word_add (word @@CMADD_Z@@) (word (8 * (@@CMADD_P@@ - (i + 1)))))) s3)`;
         `bitval (read CF s0)`; `bitval (read CF s3)`;
         `(bignum_from_memory (word @@CMADD_Z@@,(@@CMADD_P@@ - (i + 1))) s0 + 2 EXP (64 * ((@@CMADD_P@@ - (i + 1)) + 1)) * bignum_from_memory (word_add (word @@CMADD_Z@@) (word (8 * ((@@CMADD_P@@ - (i + 1)) + 1))), @@CMADD_P@@ - ((@@CMADD_P@@ - (i + 1)) + 1)) s0)`;
         `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s0`;
         `read (memory :> bytes (word @@CMADD_Z@@,8 * @@CMADD_P@@)) s3`;
         `@@CMADD_D@@:num`; `@@CMADD_C@@ * @@CMADD_A@@:num`] CMADD_TAIL_ALGEBRA) THEN
      REPEAT CONJ_TAC THENL
       [ REFL_TAC ;
         USE_THEN "QBP" ACCEPT_TAC ;
         USE_THEN "ADCREL" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ;
         USE_THEN "FRAME" ACCEPT_TAC ;
         USE_THEN "INV0" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_POSTINV" THEN
   CMADD_PRINT_GOAL "TAIL_BEFORE_FINAL" THEN
   ENSURES_FINAL_STATE_TAC THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_FINALSTATE" THEN
   ASM_REWRITE_TAC[] THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_ASM" THEN
   CMADD_MARK "TAIL_PRES_FINAL"
  ) g with e -> (print_string ("CMADD_TPRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC @@CMADD_EXEC@@ (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_TBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (GHOST_INTRO_TAC `carry:bool` `read CF` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN REWRITE_TAC[NOT_CLAUSES] THEN REFL_TAC; ALL_TAC] THEN SUBGOAL_THEN `read @@CMADD_H@@ s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `(@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) DIV (2 EXP (64 * @@CMADD_P@@)) = bitval carry /\ (@@CMADD_D@@ + @@CMADD_C@@ * @@CMADD_A@@) MOD (2 EXP (64 * @@CMADD_P@@)) = bignum_from_memory (word @@CMADD_Z@@,@@CMADD_P@@) s0` STRIP_ASSUME_TAC THENL [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; ALL_TAC ] THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]) THEN X86_STEPS_TAC @@CMADD_EXEC@@ (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]) g with e -> (print_string ("CMADD_TERMINAL_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))  ] ] ]
) g with e -> (print_string ("CMADD_EXIT_ROUTE_REFUSED: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ] ] ]