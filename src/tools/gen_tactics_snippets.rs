//! Generated deterministic replacement tables captured from the prototype
//! `research/dev-corpus/mont/gen_tactics.py` for the constructed widths 4..9
//! (T11.131.6). **Not on the verdict path.**

pub const BASE_REPLACEMENTS_5: &[(&str, &str, usize)] = &[
    (r###"  let VW_M = prove(`val (word 1594163068045332025:int64) = 1594163068045332025`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967305:int64) = 4294967305`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
"###, r###"  let VW_M = prove(`val (word 15550147896810572707:int64) = 15550147896810572707`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967307:int64) = 4294967307`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let m_word_tm = `word 15550147896810572707:int64` in
  let c_word_tm = `word 4294967307:int64` in
  let m_num_tm = mk_numeral (num_of_string "15550147896810572707") in
  let c_num_tm = mk_numeral (num_of_string "4294967307") in
  let PINMOD_W = prove(`(15550147896810572707 * 4294967307) MOD 2 EXP 64 = 1`,
      CONV_TAC NUM_REDUCE_CONV) in
"###, 1),
    (r###"    let word_factor_num k_t =
      if aconv k_t `val (word 1594163068045332025:int64)` then
        Some (1594163068045332025, true)
      else if aconv k_t `val (word 4294967305:int64)` then
        Some (4294967305, true)
      else
        try Some (dest_small_numeral k_t, false) with _ -> None in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1594163068045332025 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 4294967305 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let th' = if needrw then
                         let rw = if kind = 1 then VW_M else VW_C in
                         REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, r###"    let m_val_tm = mk_comb(val_tm, m_word_tm) in
    let c_val_tm = mk_comb(val_tm, c_word_tm) in
    let word_factor_num k_t =
      if aconv k_t m_val_tm then Some (1, true)
      else if aconv k_t c_val_tm then Some (2, true)
      else Some (0, false) in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 2 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let rw = if kind = 1 then VW_M else VW_C in
                     let th' = if needrw then REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, 1),
    (r###"    let pin_specs =
      [("mullo_s18","mullo_s172","mullo_s173");
       ("sum_s176","mullo_s191","mullo_s192");
       ("sum_s195","mullo_s208","mullo_s209");
       ("sum_s212","mullo_s223","mullo_s224")] in
"###, r###"    let pin_specs =
      [("mullo_s20","mullo_s258","mullo_s259");
       ("sum_s262","mullo_s280","mullo_s281");
       ("sum_s284","mullo_s300","mullo_s301");
       ("sum_s304","mullo_s318","mullo_s319");
       ("sum_s322","mullo_s334","mullo_s335")] in
"###, 1),
    (r###"        let inst = SPECL [`1594163068045332025`; `4294967305`; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD] in"###, r###"        let inst = SPECL [m_num_tm; c_num_tm; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD_W] in"###, 1),
    (r###"    let low_specs =
      [("sum_s175","mullo_s18","mullo_s173");
       ("sum_s194","sum_s176","mullo_s192");
       ("sum_s211","sum_s195","mullo_s209");
       ("sum_s226","sum_s212","mullo_s224")] in
"###, r###"    let low_specs =
      [("sum_s261","mullo_s20","mullo_s259");
       ("sum_s283","sum_s262","mullo_s281");
       ("sum_s303","sum_s284","mullo_s301");
       ("sum_s321","sum_s304","mullo_s319");
       ("sum_s337","sum_s322","mullo_s335")] in
"###, 1),
    (r###"    let nl = 4 in"###, r###"    let nl = 5 in"###, 1),
    (r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967305")) in"###, r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967307")) in"###, 1),
    (r###"    let pnum = npow bnum nl -/ num_of_string "4294967305" in"###, r###"    let pnum = npow bnum nl -/ num_of_string "4294967307" in"###, 1),
    (r###"      let nB = `(18446744073709551616:num)` in
      let nB2 = `(340282366920938463463374607431768211456:num)` in
      let nB3 = `(6277101735386680763835789423207666416102355444464034512896:num)` in
      let nR = `(115792089237316195423570985008687907853269984665640564039457584007913129639936:num)` in
      let nC = `(4294967305:num)` in
      let wsum4 a0 a1 a2 a3 =
        nadd a0 (nadd (nmul nB a1) (nadd (nmul nB2 a2) (nmul nB3 a3))) in
"###, r###"      let nB1 = mk_numeral (num_of_string "18446744073709551616") in
      let nB2 = mk_numeral (num_of_string "340282366920938463463374607431768211456") in
      let nB3 = mk_numeral (num_of_string "6277101735386680763835789423207666416102355444464034512896") in
      let nB4 = mk_numeral (num_of_string "115792089237316195423570985008687907853269984665640564039457584007913129639936") in
      let nR = mk_numeral (num_of_string "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576") in
      let nC = mk_numeral (num_of_string "4294967307") in
      let wsumN a0 a1 a2 a3 a4 =
        nadd a0 (nadd (nmul nB1 a1) (nadd (nmul nB2 a2) (nadd (nmul nB3 a3) ((nmul nB4 a4))))) in
"###, 1),
    (r###"      let c_real = `(&4294967305:real)` in"###, r###"      let c_real = `(&4294967307:real)` in"###, 1),
    (r###"(try MATCH_MP MONT_CELL_REAL_NUM th"###, r###"(try MATCH_MP MONT_CELL_REAL_NUM_GEN th"###, 1),
    (r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM th"###, r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM_GEN th"###, 1),
    (r###"      let rnames = ["sum_s227";"sum_s228";"sum_s229";"sum_s232"] in
      let snames = ["sum_s236";"sum_s237";"sum_s238";"sum_s239"] in
      let cnames = ["carry_s236";"carry_s237";"carry_s238";"carry_s239"] in
"###, r###"      let rnames = ["sum_s338";"sum_s339";"sum_s340";"sum_s341";"sum_s344"] in
      let snames = ["sum_s348";"sum_s349";"sum_s350";"sum_s351";"sum_s352"] in
      let cnames = ["carry_s348";"carry_s349";"carry_s350";"carry_s351";"carry_s352"] in
"###, 1),
    (r###"MONT_TEL_ADD in"###, r###"MONT_TEL_ADD_N5 in"###, 1),
    (r###"MONT_TEL_PROD in"###, r###"MONT_TEL_PROD_N5 in"###, 1),
    (r###"      let qnames = ["mullo_s172";"mullo_s191";"mullo_s208";"mullo_s223"] in
      let hnames = ["mulhi_s173";"mulhi_s192";"mulhi_s209";"mulhi_s224"] in
      let lnames = ["mullo_s173";"mullo_s192";"mullo_s209";"mullo_s224"] in
"###, r###"      let qnames = ["mullo_s258";"mullo_s280";"mullo_s300";"mullo_s318";"mullo_s334"] in
      let hnames = ["mulhi_s259";"mulhi_s281";"mulhi_s301";"mulhi_s319";"mulhi_s335"] in
      let lnames = ["mullo_s259";"mullo_s281";"mullo_s301";"mullo_s319";"mullo_s335"] in
"###, 1),
    (r###"      let p64 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let p128 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let p192 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let p256 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let rec_num = REWRITE_RULE[p64;p128;p192;p256; GSYM SUM4_WORDLIST] rec_num0 in
"###, r###"      let pw1 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let pw2 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let pw3 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let pw4 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let pw5 = ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576` in
      let rec_num = REWRITE_RULE[pw1;pw2;pw3;pw4;pw5; GSYM WEIGHTED_WORDLIST_N5] rec_num0 in
"###, 1),
    (r###"      let q_t = wsum4 (nv "mullo_s172") (nv "mullo_s191") (nv "mullo_s208") (nv "mullo_s223") in
      let h_t = wsum4 (nv "mulhi_s173") (nv "mulhi_s192") (nv "mulhi_s209") (nv "mulhi_s224") in
      let l_t = wsum4 (nv "mullo_s173") (nv "mullo_s192") (nv "mullo_s209") (nv "mullo_s224") in
      let rlow_t = wsum4 (nv "sum_s227") (nv "sum_s228") (nv "sum_s229") (nv "sum_s232") in
      let sval_t = wsum4 (nv "sum_s236") (nv "sum_s237") (nv "sum_s238") (nv "sum_s239") in
      let s_t = nv "sum_s235" in
      let tv_t = nadd (nv "sum_s227")
          (nadd (nmul nB (nv "sum_s228"))
            (nadd (nmul nB2 (nv "sum_s229"))
              (nadd (nmul nB3 (nv "sum_s232")) (nmul nR s_t)))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM4_WORD_LT_R in
"###, r###"      let q_t = wsumN (nv "mullo_s258") (nv "mullo_s280") (nv "mullo_s300") (nv "mullo_s318") (nv "mullo_s334") in
      let h_t = wsumN (nv "mulhi_s259") (nv "mulhi_s281") (nv "mulhi_s301") (nv "mulhi_s319") (nv "mulhi_s335") in
      let l_t = wsumN (nv "mullo_s259") (nv "mullo_s281") (nv "mullo_s301") (nv "mullo_s319") (nv "mullo_s335") in
      let rlow_t = wsumN (nv "sum_s338") (nv "sum_s339") (nv "sum_s340") (nv "sum_s341") (nv "sum_s344") in
      let sval_t = wsumN (nv "sum_s348") (nv "sum_s349") (nv "sum_s350") (nv "sum_s351") (nv "sum_s352") in
      let s_t = nv "sum_s347" in
      let tv_t = (nadd (nv "sum_s338") (nadd (nmul nB1 (nv "sum_s339")) (nadd (nmul nB2 (nv "sum_s340")) (nadd (nmul nB3 (nv "sum_s341")) (nadd (nmul nB4 (nv "sum_s344")) (nmul nR s_t)))))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT_N5 in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM_WORD_LT_R_N5 in
"###, 1),
    (r###"        find_terms (fun x -> aconv x `p_dev_n4`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n4; p256] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC in"###, r###"        find_terms (fun x -> aconv x `p_dev_n5`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n5; pw5] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC_N5 in"###, 1),
    (r###"      let c_t = nb "carry_s239" in
      let c_le1 = SPEC (bv "carry_s239") BITVAL_BOUND in"###, r###"      let c_t = nb "carry_s352" in
      let c_le1 = SPEC (bv "carry_s352") BITVAL_BOUND in"###, 1),
    (r###"        has_name "carry_s242" tm && has_name "sum_s242" tm && has_name "carry_s239" tm) ths in"###, r###"        has_name "carry_s355" tm && has_name "sum_s355" tm && has_name "carry_s352" tm) ths in"###, 1),
    (r###"      let mask_w = wv "sum_s242" in
      let cond_inst = SPECL [wv "sum_s235"; bv "carry_s239"; cond_w] MONT_COND_SPEC in"###, r###"      let mask_w = wv "sum_s355" in
      let cond_inst = SPECL [wv "sum_s347"; bv "carry_s352"; cond_w] MONT_COND_SPEC in"###, 1),
    (r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s242"] MONT_MASK_EQ in"###, r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s355"] MONT_MASK_EQ in"###, 1),
    (r###"      let sel_inst = SPECL
        [wv "sum_s236"; wv "sum_s237"; wv "sum_s238"; wv "sum_s239";
         wv "sum_s227"; wv "sum_s228"; wv "sum_s229"; wv "sum_s232";
         cond_w; mask_w] MONT_SELECT_SUM in
"###, r###"      let sel_inst = SPECL
        [wv "sum_s348";
         wv "sum_s349";
         wv "sum_s350";
         wv "sum_s351";
         wv "sum_s352";
         wv "sum_s338";
         wv "sum_s339";
         wv "sum_s340";
         wv "sum_s341";
         wv "sum_s344";
         cond_w; mask_w] MONT_SELECT_SUM_N5 in
"###, 1),
    (r###"MONT_CORRECTION_N4 in"###, r###"MONT_CORRECTION_N5 in"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,5) s0`"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,5) s0`"###, 1),
    (r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256)"###, r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N5_EXEC (1--373) (1--373)"###, 1),
    (r###"   (let rec_eq_tm = `&(a * b + 2 EXP 256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
     &(2 EXP 256 *
       (val(sum_s227:int64) + 2 EXP 64 * val(sum_s228:int64) + 2 EXP 128 * val(sum_s229:int64) + 2 EXP 192 * val(sum_s232:int64) + 2 EXP 256 * val(sum_s235:int64)) +
       (2 EXP 64 * (val(mulhi_s173:int64) + 2 EXP 64 * val(mulhi_s192:int64) + 2 EXP 128 * val(mulhi_s209:int64) + 2 EXP 192 * val(mulhi_s224:int64)) + (val(mullo_s173:int64) + 2 EXP 64 * val(mullo_s192:int64) + 2 EXP 128 * val(mullo_s209:int64) + 2 EXP 192 * val(mullo_s224:int64))))` in
"###, r###"   (let rec_eq_tm = `&(a * b + 2 EXP 320 * bignum_of_wordlist[mullo_s258;mullo_s280;mullo_s300;mullo_s318;mullo_s334]) =
      &(2 EXP 320 *
        (val(sum_s338:int64) + 2 EXP 64 * val(sum_s339:int64) + 2 EXP 128 * val(sum_s340:int64) + 2 EXP 192 * val(sum_s341:int64) + 2 EXP 256 * val(sum_s344:int64) + 2 EXP 320 * val(sum_s347:int64)) +
        (2 EXP 64 * (val(mulhi_s259:int64) + 2 EXP 64 * val(mulhi_s281:int64) + 2 EXP 128 * val(mulhi_s301:int64) + 2 EXP 192 * val(mulhi_s319:int64) + 2 EXP 256 * val(mulhi_s335:int64)) + (val(mullo_s259:int64) + 2 EXP 64 * val(mullo_s281:int64) + 2 EXP 128 * val(mullo_s301:int64) + 2 EXP 192 * val(mullo_s319:int64) + 2 EXP 256 * val(mullo_s335:int64))))` in
"###, 1),
    (r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
        REWRITE_TAC[p1;p2;p3;p4] THEN
        REWRITE_TAC[prod4] THEN"###, r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n5] THEN
        REWRITE_TAC[p1;p2;p3;p4;p5] THEN
        REWRITE_TAC[prod5] THEN"###, 1),
    (r###"       (REWRITE_TAC[p_dev_n4;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          GSYM MULT_ASSOC] THEN
"###, r###"       (REWRITE_TAC[p_dev_n5;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576`;
          GSYM MULT_ASSOC] THEN
"###, 1),
];

pub const BASE_REPLACEMENTS_6: &[(&str, &str, usize)] = &[
    (r###"  let VW_M = prove(`val (word 1594163068045332025:int64) = 1594163068045332025`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967305:int64) = 4294967305`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
"###, r###"  let VW_M = prove(`val (word 6003378248814972613:int64) = 6003378248814972613`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967309:int64) = 4294967309`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let m_word_tm = `word 6003378248814972613:int64` in
  let c_word_tm = `word 4294967309:int64` in
  let m_num_tm = mk_numeral (num_of_string "6003378248814972613") in
  let c_num_tm = mk_numeral (num_of_string "4294967309") in
  let PINMOD_W = prove(`(6003378248814972613 * 4294967309) MOD 2 EXP 64 = 1`,
      CONV_TAC NUM_REDUCE_CONV) in
"###, 1),
    (r###"    let word_factor_num k_t =
      if aconv k_t `val (word 1594163068045332025:int64)` then
        Some (1594163068045332025, true)
      else if aconv k_t `val (word 4294967305:int64)` then
        Some (4294967305, true)
      else
        try Some (dest_small_numeral k_t, false) with _ -> None in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1594163068045332025 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 4294967305 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let th' = if needrw then
                         let rw = if kind = 1 then VW_M else VW_C in
                         REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, r###"    let m_val_tm = mk_comb(val_tm, m_word_tm) in
    let c_val_tm = mk_comb(val_tm, c_word_tm) in
    let word_factor_num k_t =
      if aconv k_t m_val_tm then Some (1, true)
      else if aconv k_t c_val_tm then Some (2, true)
      else Some (0, false) in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 2 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let rw = if kind = 1 then VW_M else VW_C in
                     let th' = if needrw then REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, 1),
    (r###"    let pin_specs =
      [("mullo_s18","mullo_s172","mullo_s173");
       ("sum_s176","mullo_s191","mullo_s192");
       ("sum_s195","mullo_s208","mullo_s209");
       ("sum_s212","mullo_s223","mullo_s224")] in
"###, r###"    let pin_specs =
      [("mullo_s22","mullo_s362","mullo_s363");
       ("sum_s366","mullo_s387","mullo_s388");
       ("sum_s391","mullo_s410","mullo_s411");
       ("sum_s414","mullo_s431","mullo_s432");
       ("sum_s435","mullo_s450","mullo_s451");
       ("sum_s454","mullo_s467","mullo_s468")] in
"###, 1),
    (r###"        let inst = SPECL [`1594163068045332025`; `4294967305`; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD] in"###, r###"        let inst = SPECL [m_num_tm; c_num_tm; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD_W] in"###, 1),
    (r###"    let low_specs =
      [("sum_s175","mullo_s18","mullo_s173");
       ("sum_s194","sum_s176","mullo_s192");
       ("sum_s211","sum_s195","mullo_s209");
       ("sum_s226","sum_s212","mullo_s224")] in
"###, r###"    let low_specs =
      [("sum_s365","mullo_s22","mullo_s363");
       ("sum_s390","sum_s366","mullo_s388");
       ("sum_s413","sum_s391","mullo_s411");
       ("sum_s434","sum_s414","mullo_s432");
       ("sum_s453","sum_s435","mullo_s451");
       ("sum_s470","sum_s454","mullo_s468")] in
"###, 1),
    (r###"    let nl = 4 in"###, r###"    let nl = 6 in"###, 1),
    (r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967305")) in"###, r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967309")) in"###, 1),
    (r###"    let pnum = npow bnum nl -/ num_of_string "4294967305" in"###, r###"    let pnum = npow bnum nl -/ num_of_string "4294967309" in"###, 1),
    (r###"      let nB = `(18446744073709551616:num)` in
      let nB2 = `(340282366920938463463374607431768211456:num)` in
      let nB3 = `(6277101735386680763835789423207666416102355444464034512896:num)` in
      let nR = `(115792089237316195423570985008687907853269984665640564039457584007913129639936:num)` in
      let nC = `(4294967305:num)` in
      let wsum4 a0 a1 a2 a3 =
        nadd a0 (nadd (nmul nB a1) (nadd (nmul nB2 a2) (nmul nB3 a3))) in
"###, r###"      let nB1 = mk_numeral (num_of_string "18446744073709551616") in
      let nB2 = mk_numeral (num_of_string "340282366920938463463374607431768211456") in
      let nB3 = mk_numeral (num_of_string "6277101735386680763835789423207666416102355444464034512896") in
      let nB4 = mk_numeral (num_of_string "115792089237316195423570985008687907853269984665640564039457584007913129639936") in
      let nB5 = mk_numeral (num_of_string "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576") in
      let nR = mk_numeral (num_of_string "39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816") in
      let nC = mk_numeral (num_of_string "4294967309") in
      let wsumN a0 a1 a2 a3 a4 a5 =
        nadd a0 (nadd (nmul nB1 a1) (nadd (nmul nB2 a2) (nadd (nmul nB3 a3) (nadd (nmul nB4 a4) ((nmul nB5 a5)))))) in
"###, 1),
    (r###"      let c_real = `(&4294967305:real)` in"###, r###"      let c_real = `(&4294967309:real)` in"###, 1),
    (r###"(try MATCH_MP MONT_CELL_REAL_NUM th"###, r###"(try MATCH_MP MONT_CELL_REAL_NUM_GEN th"###, 1),
    (r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM th"###, r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM_GEN th"###, 1),
    (r###"      let rnames = ["sum_s227";"sum_s228";"sum_s229";"sum_s232"] in
      let snames = ["sum_s236";"sum_s237";"sum_s238";"sum_s239"] in
      let cnames = ["carry_s236";"carry_s237";"carry_s238";"carry_s239"] in
"###, r###"      let rnames = ["sum_s471";"sum_s472";"sum_s473";"sum_s474";"sum_s475";"sum_s478"] in
      let snames = ["sum_s482";"sum_s483";"sum_s484";"sum_s485";"sum_s486";"sum_s487"] in
      let cnames = ["carry_s482";"carry_s483";"carry_s484";"carry_s485";"carry_s486";"carry_s487"] in
"###, 1),
    (r###"MONT_TEL_ADD in"###, r###"MONT_TEL_ADD_N6 in"###, 1),
    (r###"MONT_TEL_PROD in"###, r###"MONT_TEL_PROD_N6 in"###, 1),
    (r###"      let qnames = ["mullo_s172";"mullo_s191";"mullo_s208";"mullo_s223"] in
      let hnames = ["mulhi_s173";"mulhi_s192";"mulhi_s209";"mulhi_s224"] in
      let lnames = ["mullo_s173";"mullo_s192";"mullo_s209";"mullo_s224"] in
"###, r###"      let qnames = ["mullo_s362";"mullo_s387";"mullo_s410";"mullo_s431";"mullo_s450";"mullo_s467"] in
      let hnames = ["mulhi_s363";"mulhi_s388";"mulhi_s411";"mulhi_s432";"mulhi_s451";"mulhi_s468"] in
      let lnames = ["mullo_s363";"mullo_s388";"mullo_s411";"mullo_s432";"mullo_s451";"mullo_s468"] in
"###, 1),
    (r###"      let p64 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let p128 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let p192 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let p256 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let rec_num = REWRITE_RULE[p64;p128;p192;p256; GSYM SUM4_WORDLIST] rec_num0 in
"###, r###"      let pw1 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let pw2 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let pw3 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let pw4 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let pw5 = ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576` in
      let pw6 = ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816` in
      let rec_num = REWRITE_RULE[pw1;pw2;pw3;pw4;pw5;pw6; GSYM WEIGHTED_WORDLIST_N6] rec_num0 in
"###, 1),
    (r###"      let q_t = wsum4 (nv "mullo_s172") (nv "mullo_s191") (nv "mullo_s208") (nv "mullo_s223") in
      let h_t = wsum4 (nv "mulhi_s173") (nv "mulhi_s192") (nv "mulhi_s209") (nv "mulhi_s224") in
      let l_t = wsum4 (nv "mullo_s173") (nv "mullo_s192") (nv "mullo_s209") (nv "mullo_s224") in
      let rlow_t = wsum4 (nv "sum_s227") (nv "sum_s228") (nv "sum_s229") (nv "sum_s232") in
      let sval_t = wsum4 (nv "sum_s236") (nv "sum_s237") (nv "sum_s238") (nv "sum_s239") in
      let s_t = nv "sum_s235" in
      let tv_t = nadd (nv "sum_s227")
          (nadd (nmul nB (nv "sum_s228"))
            (nadd (nmul nB2 (nv "sum_s229"))
              (nadd (nmul nB3 (nv "sum_s232")) (nmul nR s_t)))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM4_WORD_LT_R in
"###, r###"      let q_t = wsumN (nv "mullo_s362") (nv "mullo_s387") (nv "mullo_s410") (nv "mullo_s431") (nv "mullo_s450") (nv "mullo_s467") in
      let h_t = wsumN (nv "mulhi_s363") (nv "mulhi_s388") (nv "mulhi_s411") (nv "mulhi_s432") (nv "mulhi_s451") (nv "mulhi_s468") in
      let l_t = wsumN (nv "mullo_s363") (nv "mullo_s388") (nv "mullo_s411") (nv "mullo_s432") (nv "mullo_s451") (nv "mullo_s468") in
      let rlow_t = wsumN (nv "sum_s471") (nv "sum_s472") (nv "sum_s473") (nv "sum_s474") (nv "sum_s475") (nv "sum_s478") in
      let sval_t = wsumN (nv "sum_s482") (nv "sum_s483") (nv "sum_s484") (nv "sum_s485") (nv "sum_s486") (nv "sum_s487") in
      let s_t = nv "sum_s481" in
      let tv_t = (nadd (nv "sum_s471") (nadd (nmul nB1 (nv "sum_s472")) (nadd (nmul nB2 (nv "sum_s473")) (nadd (nmul nB3 (nv "sum_s474")) (nadd (nmul nB4 (nv "sum_s475")) (nadd (nmul nB5 (nv "sum_s478")) (nmul nR s_t))))))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT_N6 in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM_WORD_LT_R_N6 in
"###, 1),
    (r###"        find_terms (fun x -> aconv x `p_dev_n4`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n4; p256] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC in"###, r###"        find_terms (fun x -> aconv x `p_dev_n6`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n6; pw6] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC_N6 in"###, 1),
    (r###"      let c_t = nb "carry_s239" in
      let c_le1 = SPEC (bv "carry_s239") BITVAL_BOUND in"###, r###"      let c_t = nb "carry_s487" in
      let c_le1 = SPEC (bv "carry_s487") BITVAL_BOUND in"###, 1),
    (r###"        has_name "carry_s242" tm && has_name "sum_s242" tm && has_name "carry_s239" tm) ths in"###, r###"        has_name "carry_s490" tm && has_name "sum_s490" tm && has_name "carry_s487" tm) ths in"###, 1),
    (r###"      let mask_w = wv "sum_s242" in
      let cond_inst = SPECL [wv "sum_s235"; bv "carry_s239"; cond_w] MONT_COND_SPEC in"###, r###"      let mask_w = wv "sum_s490" in
      let cond_inst = SPECL [wv "sum_s481"; bv "carry_s487"; cond_w] MONT_COND_SPEC in"###, 1),
    (r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s242"] MONT_MASK_EQ in"###, r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s490"] MONT_MASK_EQ in"###, 1),
    (r###"      let sel_inst = SPECL
        [wv "sum_s236"; wv "sum_s237"; wv "sum_s238"; wv "sum_s239";
         wv "sum_s227"; wv "sum_s228"; wv "sum_s229"; wv "sum_s232";
         cond_w; mask_w] MONT_SELECT_SUM in
"###, r###"      let sel_inst = SPECL
        [wv "sum_s482";
         wv "sum_s483";
         wv "sum_s484";
         wv "sum_s485";
         wv "sum_s486";
         wv "sum_s487";
         wv "sum_s471";
         wv "sum_s472";
         wv "sum_s473";
         wv "sum_s474";
         wv "sum_s475";
         wv "sum_s478";
         cond_w; mask_w] MONT_SELECT_SUM_N6 in
"###, 1),
    (r###"MONT_CORRECTION_N4 in"###, r###"MONT_CORRECTION_N6 in"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,6) s0`"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,6) s0`"###, 1),
    (r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256)"###, r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N6_EXEC (1--511) (1--511)"###, 1),
    (r###"   (let rec_eq_tm = `&(a * b + 2 EXP 256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
     &(2 EXP 256 *
       (val(sum_s227:int64) + 2 EXP 64 * val(sum_s228:int64) + 2 EXP 128 * val(sum_s229:int64) + 2 EXP 192 * val(sum_s232:int64) + 2 EXP 256 * val(sum_s235:int64)) +
       (2 EXP 64 * (val(mulhi_s173:int64) + 2 EXP 64 * val(mulhi_s192:int64) + 2 EXP 128 * val(mulhi_s209:int64) + 2 EXP 192 * val(mulhi_s224:int64)) + (val(mullo_s173:int64) + 2 EXP 64 * val(mullo_s192:int64) + 2 EXP 128 * val(mullo_s209:int64) + 2 EXP 192 * val(mullo_s224:int64))))` in
"###, r###"   (let rec_eq_tm = `&(a * b + 2 EXP 384 * bignum_of_wordlist[mullo_s362;mullo_s387;mullo_s410;mullo_s431;mullo_s450;mullo_s467]) =
      &(2 EXP 384 *
        (val(sum_s471:int64) + 2 EXP 64 * val(sum_s472:int64) + 2 EXP 128 * val(sum_s473:int64) + 2 EXP 192 * val(sum_s474:int64) + 2 EXP 256 * val(sum_s475:int64) + 2 EXP 320 * val(sum_s478:int64) + 2 EXP 384 * val(sum_s481:int64)) +
        (2 EXP 64 * (val(mulhi_s363:int64) + 2 EXP 64 * val(mulhi_s388:int64) + 2 EXP 128 * val(mulhi_s411:int64) + 2 EXP 192 * val(mulhi_s432:int64) + 2 EXP 256 * val(mulhi_s451:int64) + 2 EXP 320 * val(mulhi_s468:int64)) + (val(mullo_s363:int64) + 2 EXP 64 * val(mullo_s388:int64) + 2 EXP 128 * val(mullo_s411:int64) + 2 EXP 192 * val(mullo_s432:int64) + 2 EXP 256 * val(mullo_s451:int64) + 2 EXP 320 * val(mullo_s468:int64))))` in
"###, 1),
    (r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
        REWRITE_TAC[p1;p2;p3;p4] THEN
        REWRITE_TAC[prod4] THEN"###, r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n6] THEN
        REWRITE_TAC[p1;p2;p3;p4;p5;p6] THEN
        REWRITE_TAC[prod6] THEN"###, 1),
    (r###"       (REWRITE_TAC[p_dev_n4;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          GSYM MULT_ASSOC] THEN
"###, r###"       (REWRITE_TAC[p_dev_n6;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576`;
          ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816`;
          GSYM MULT_ASSOC] THEN
"###, 1),
];

pub const BASE_REPLACEMENTS_7: &[(&str, &str, usize)] = &[
    (r###"  let VW_M = prove(`val (word 1594163068045332025:int64) = 1594163068045332025`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967305:int64) = 4294967305`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
"###, r###"  let VW_M = prove(`val (word 7460683158681218799:int64) = 7460683158681218799`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967311:int64) = 4294967311`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let m_word_tm = `word 7460683158681218799:int64` in
  let c_word_tm = `word 4294967311:int64` in
  let m_num_tm = mk_numeral (num_of_string "7460683158681218799") in
  let c_num_tm = mk_numeral (num_of_string "4294967311") in
  let PINMOD_W = prove(`(7460683158681218799 * 4294967311) MOD 2 EXP 64 = 1`,
      CONV_TAC NUM_REDUCE_CONV) in
"###, 1),
    (r###"    let word_factor_num k_t =
      if aconv k_t `val (word 1594163068045332025:int64)` then
        Some (1594163068045332025, true)
      else if aconv k_t `val (word 4294967305:int64)` then
        Some (4294967305, true)
      else
        try Some (dest_small_numeral k_t, false) with _ -> None in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1594163068045332025 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 4294967305 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let th' = if needrw then
                         let rw = if kind = 1 then VW_M else VW_C in
                         REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, r###"    let m_val_tm = mk_comb(val_tm, m_word_tm) in
    let c_val_tm = mk_comb(val_tm, c_word_tm) in
    let word_factor_num k_t =
      if aconv k_t m_val_tm then Some (1, true)
      else if aconv k_t c_val_tm then Some (2, true)
      else Some (0, false) in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 2 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let rw = if kind = 1 then VW_M else VW_C in
                     let th' = if needrw then REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, 1),
    (r###"    let pin_specs =
      [("mullo_s18","mullo_s172","mullo_s173");
       ("sum_s176","mullo_s191","mullo_s192");
       ("sum_s195","mullo_s208","mullo_s209");
       ("sum_s212","mullo_s223","mullo_s224")] in
"###, r###"    let pin_specs =
      [("mullo_s24","mullo_s484","mullo_s485");
       ("sum_s488","mullo_s512","mullo_s513");
       ("sum_s516","mullo_s538","mullo_s539");
       ("sum_s542","mullo_s562","mullo_s563");
       ("sum_s566","mullo_s584","mullo_s585");
       ("sum_s588","mullo_s604","mullo_s605");
       ("sum_s608","mullo_s622","mullo_s623")] in
"###, 1),
    (r###"        let inst = SPECL [`1594163068045332025`; `4294967305`; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD] in"###, r###"        let inst = SPECL [m_num_tm; c_num_tm; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD_W] in"###, 1),
    (r###"    let low_specs =
      [("sum_s175","mullo_s18","mullo_s173");
       ("sum_s194","sum_s176","mullo_s192");
       ("sum_s211","sum_s195","mullo_s209");
       ("sum_s226","sum_s212","mullo_s224")] in
"###, r###"    let low_specs =
      [("sum_s487","mullo_s24","mullo_s485");
       ("sum_s515","sum_s488","mullo_s513");
       ("sum_s541","sum_s516","mullo_s539");
       ("sum_s565","sum_s542","mullo_s563");
       ("sum_s587","sum_s566","mullo_s585");
       ("sum_s607","sum_s588","mullo_s605");
       ("sum_s625","sum_s608","mullo_s623")] in
"###, 1),
    (r###"    let nl = 4 in"###, r###"    let nl = 7 in"###, 1),
    (r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967305")) in"###, r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967311")) in"###, 1),
    (r###"    let pnum = npow bnum nl -/ num_of_string "4294967305" in"###, r###"    let pnum = npow bnum nl -/ num_of_string "4294967311" in"###, 1),
    (r###"      let nB = `(18446744073709551616:num)` in
      let nB2 = `(340282366920938463463374607431768211456:num)` in
      let nB3 = `(6277101735386680763835789423207666416102355444464034512896:num)` in
      let nR = `(115792089237316195423570985008687907853269984665640564039457584007913129639936:num)` in
      let nC = `(4294967305:num)` in
      let wsum4 a0 a1 a2 a3 =
        nadd a0 (nadd (nmul nB a1) (nadd (nmul nB2 a2) (nmul nB3 a3))) in
"###, r###"      let nB1 = mk_numeral (num_of_string "18446744073709551616") in
      let nB2 = mk_numeral (num_of_string "340282366920938463463374607431768211456") in
      let nB3 = mk_numeral (num_of_string "6277101735386680763835789423207666416102355444464034512896") in
      let nB4 = mk_numeral (num_of_string "115792089237316195423570985008687907853269984665640564039457584007913129639936") in
      let nB5 = mk_numeral (num_of_string "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576") in
      let nB6 = mk_numeral (num_of_string "39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816") in
      let nR = mk_numeral (num_of_string "726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656") in
      let nC = mk_numeral (num_of_string "4294967311") in
      let wsumN a0 a1 a2 a3 a4 a5 a6 =
        nadd a0 (nadd (nmul nB1 a1) (nadd (nmul nB2 a2) (nadd (nmul nB3 a3) (nadd (nmul nB4 a4) (nadd (nmul nB5 a5) ((nmul nB6 a6))))))) in
"###, 1),
    (r###"      let c_real = `(&4294967305:real)` in"###, r###"      let c_real = `(&4294967311:real)` in"###, 1),
    (r###"(try MATCH_MP MONT_CELL_REAL_NUM th"###, r###"(try MATCH_MP MONT_CELL_REAL_NUM_GEN th"###, 1),
    (r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM th"###, r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM_GEN th"###, 1),
    (r###"      let rnames = ["sum_s227";"sum_s228";"sum_s229";"sum_s232"] in
      let snames = ["sum_s236";"sum_s237";"sum_s238";"sum_s239"] in
      let cnames = ["carry_s236";"carry_s237";"carry_s238";"carry_s239"] in
"###, r###"      let rnames = ["sum_s626";"sum_s627";"sum_s628";"sum_s629";"sum_s630";"sum_s631";"sum_s634"] in
      let snames = ["sum_s638";"sum_s639";"sum_s640";"sum_s641";"sum_s642";"sum_s643";"sum_s644"] in
      let cnames = ["carry_s638";"carry_s639";"carry_s640";"carry_s641";"carry_s642";"carry_s643";"carry_s644"] in
"###, 1),
    (r###"MONT_TEL_ADD in"###, r###"MONT_TEL_ADD_N7 in"###, 1),
    (r###"MONT_TEL_PROD in"###, r###"MONT_TEL_PROD_N7 in"###, 1),
    (r###"      let qnames = ["mullo_s172";"mullo_s191";"mullo_s208";"mullo_s223"] in
      let hnames = ["mulhi_s173";"mulhi_s192";"mulhi_s209";"mulhi_s224"] in
      let lnames = ["mullo_s173";"mullo_s192";"mullo_s209";"mullo_s224"] in
"###, r###"      let qnames = ["mullo_s484";"mullo_s512";"mullo_s538";"mullo_s562";"mullo_s584";"mullo_s604";"mullo_s622"] in
      let hnames = ["mulhi_s485";"mulhi_s513";"mulhi_s539";"mulhi_s563";"mulhi_s585";"mulhi_s605";"mulhi_s623"] in
      let lnames = ["mullo_s485";"mullo_s513";"mullo_s539";"mullo_s563";"mullo_s585";"mullo_s605";"mullo_s623"] in
"###, 1),
    (r###"      let p64 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let p128 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let p192 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let p256 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let rec_num = REWRITE_RULE[p64;p128;p192;p256; GSYM SUM4_WORDLIST] rec_num0 in
"###, r###"      let pw1 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let pw2 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let pw3 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let pw4 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let pw5 = ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576` in
      let pw6 = ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816` in
      let pw7 = ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656` in
      let rec_num = REWRITE_RULE[pw1;pw2;pw3;pw4;pw5;pw6;pw7; GSYM WEIGHTED_WORDLIST_N7] rec_num0 in
"###, 1),
    (r###"      let q_t = wsum4 (nv "mullo_s172") (nv "mullo_s191") (nv "mullo_s208") (nv "mullo_s223") in
      let h_t = wsum4 (nv "mulhi_s173") (nv "mulhi_s192") (nv "mulhi_s209") (nv "mulhi_s224") in
      let l_t = wsum4 (nv "mullo_s173") (nv "mullo_s192") (nv "mullo_s209") (nv "mullo_s224") in
      let rlow_t = wsum4 (nv "sum_s227") (nv "sum_s228") (nv "sum_s229") (nv "sum_s232") in
      let sval_t = wsum4 (nv "sum_s236") (nv "sum_s237") (nv "sum_s238") (nv "sum_s239") in
      let s_t = nv "sum_s235" in
      let tv_t = nadd (nv "sum_s227")
          (nadd (nmul nB (nv "sum_s228"))
            (nadd (nmul nB2 (nv "sum_s229"))
              (nadd (nmul nB3 (nv "sum_s232")) (nmul nR s_t)))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM4_WORD_LT_R in
"###, r###"      let q_t = wsumN (nv "mullo_s484") (nv "mullo_s512") (nv "mullo_s538") (nv "mullo_s562") (nv "mullo_s584") (nv "mullo_s604") (nv "mullo_s622") in
      let h_t = wsumN (nv "mulhi_s485") (nv "mulhi_s513") (nv "mulhi_s539") (nv "mulhi_s563") (nv "mulhi_s585") (nv "mulhi_s605") (nv "mulhi_s623") in
      let l_t = wsumN (nv "mullo_s485") (nv "mullo_s513") (nv "mullo_s539") (nv "mullo_s563") (nv "mullo_s585") (nv "mullo_s605") (nv "mullo_s623") in
      let rlow_t = wsumN (nv "sum_s626") (nv "sum_s627") (nv "sum_s628") (nv "sum_s629") (nv "sum_s630") (nv "sum_s631") (nv "sum_s634") in
      let sval_t = wsumN (nv "sum_s638") (nv "sum_s639") (nv "sum_s640") (nv "sum_s641") (nv "sum_s642") (nv "sum_s643") (nv "sum_s644") in
      let s_t = nv "sum_s637" in
      let tv_t = (nadd (nv "sum_s626") (nadd (nmul nB1 (nv "sum_s627")) (nadd (nmul nB2 (nv "sum_s628")) (nadd (nmul nB3 (nv "sum_s629")) (nadd (nmul nB4 (nv "sum_s630")) (nadd (nmul nB5 (nv "sum_s631")) (nadd (nmul nB6 (nv "sum_s634")) (nmul nR s_t)))))))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT_N7 in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM_WORD_LT_R_N7 in
"###, 1),
    (r###"        find_terms (fun x -> aconv x `p_dev_n4`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n4; p256] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC in"###, r###"        find_terms (fun x -> aconv x `p_dev_n7`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n7; pw7] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC_N7 in"###, 1),
    (r###"      let c_t = nb "carry_s239" in
      let c_le1 = SPEC (bv "carry_s239") BITVAL_BOUND in"###, r###"      let c_t = nb "carry_s644" in
      let c_le1 = SPEC (bv "carry_s644") BITVAL_BOUND in"###, 1),
    (r###"        has_name "carry_s242" tm && has_name "sum_s242" tm && has_name "carry_s239" tm) ths in"###, r###"        has_name "carry_s647" tm && has_name "sum_s647" tm && has_name "carry_s644" tm) ths in"###, 1),
    (r###"      let mask_w = wv "sum_s242" in
      let cond_inst = SPECL [wv "sum_s235"; bv "carry_s239"; cond_w] MONT_COND_SPEC in"###, r###"      let mask_w = wv "sum_s647" in
      let cond_inst = SPECL [wv "sum_s637"; bv "carry_s644"; cond_w] MONT_COND_SPEC in"###, 1),
    (r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s242"] MONT_MASK_EQ in"###, r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s647"] MONT_MASK_EQ in"###, 1),
    (r###"      let sel_inst = SPECL
        [wv "sum_s236"; wv "sum_s237"; wv "sum_s238"; wv "sum_s239";
         wv "sum_s227"; wv "sum_s228"; wv "sum_s229"; wv "sum_s232";
         cond_w; mask_w] MONT_SELECT_SUM in
"###, r###"      let sel_inst = SPECL
        [wv "sum_s638";
         wv "sum_s639";
         wv "sum_s640";
         wv "sum_s641";
         wv "sum_s642";
         wv "sum_s643";
         wv "sum_s644";
         wv "sum_s626";
         wv "sum_s627";
         wv "sum_s628";
         wv "sum_s629";
         wv "sum_s630";
         wv "sum_s631";
         wv "sum_s634";
         cond_w; mask_w] MONT_SELECT_SUM_N7 in
"###, 1),
    (r###"MONT_CORRECTION_N4 in"###, r###"MONT_CORRECTION_N7 in"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,7) s0`"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,7) s0`"###, 1),
    (r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256)"###, r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N7_EXEC (1--672) (1--672)"###, 1),
    (r###"   (let rec_eq_tm = `&(a * b + 2 EXP 256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
     &(2 EXP 256 *
       (val(sum_s227:int64) + 2 EXP 64 * val(sum_s228:int64) + 2 EXP 128 * val(sum_s229:int64) + 2 EXP 192 * val(sum_s232:int64) + 2 EXP 256 * val(sum_s235:int64)) +
       (2 EXP 64 * (val(mulhi_s173:int64) + 2 EXP 64 * val(mulhi_s192:int64) + 2 EXP 128 * val(mulhi_s209:int64) + 2 EXP 192 * val(mulhi_s224:int64)) + (val(mullo_s173:int64) + 2 EXP 64 * val(mullo_s192:int64) + 2 EXP 128 * val(mullo_s209:int64) + 2 EXP 192 * val(mullo_s224:int64))))` in
"###, r###"   (let rec_eq_tm = `&(a * b + 2 EXP 448 * bignum_of_wordlist[mullo_s484;mullo_s512;mullo_s538;mullo_s562;mullo_s584;mullo_s604;mullo_s622]) =
      &(2 EXP 448 *
        (val(sum_s626:int64) + 2 EXP 64 * val(sum_s627:int64) + 2 EXP 128 * val(sum_s628:int64) + 2 EXP 192 * val(sum_s629:int64) + 2 EXP 256 * val(sum_s630:int64) + 2 EXP 320 * val(sum_s631:int64) + 2 EXP 384 * val(sum_s634:int64) + 2 EXP 448 * val(sum_s637:int64)) +
        (2 EXP 64 * (val(mulhi_s485:int64) + 2 EXP 64 * val(mulhi_s513:int64) + 2 EXP 128 * val(mulhi_s539:int64) + 2 EXP 192 * val(mulhi_s563:int64) + 2 EXP 256 * val(mulhi_s585:int64) + 2 EXP 320 * val(mulhi_s605:int64) + 2 EXP 384 * val(mulhi_s623:int64)) + (val(mullo_s485:int64) + 2 EXP 64 * val(mullo_s513:int64) + 2 EXP 128 * val(mullo_s539:int64) + 2 EXP 192 * val(mullo_s563:int64) + 2 EXP 256 * val(mullo_s585:int64) + 2 EXP 320 * val(mullo_s605:int64) + 2 EXP 384 * val(mullo_s623:int64))))` in
"###, 1),
    (r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
        REWRITE_TAC[p1;p2;p3;p4] THEN
        REWRITE_TAC[prod4] THEN"###, r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n7] THEN
        REWRITE_TAC[p1;p2;p3;p4;p5;p6;p7] THEN
        REWRITE_TAC[prod7] THEN"###, 1),
    (r###"       (REWRITE_TAC[p_dev_n4;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          GSYM MULT_ASSOC] THEN
"###, r###"       (REWRITE_TAC[p_dev_n7;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576`;
          ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816`;
          ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656`;
          GSYM MULT_ASSOC] THEN
"###, 1),
];

pub const BASE_REPLACEMENTS_8: &[(&str, &str, usize)] = &[
    (r###"  let VW_M = prove(`val (word 1594163068045332025:int64) = 1594163068045332025`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967305:int64) = 4294967305`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
"###, r###"  let VW_M = prove(`val (word 7659547712252080369:int64) = 7659547712252080369`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967313:int64) = 4294967313`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let m_word_tm = `word 7659547712252080369:int64` in
  let c_word_tm = `word 4294967313:int64` in
  let m_num_tm = mk_numeral (num_of_string "7659547712252080369") in
  let c_num_tm = mk_numeral (num_of_string "4294967313") in
  let PINMOD_W = prove(`(7659547712252080369 * 4294967313) MOD 2 EXP 64 = 1`,
      CONV_TAC NUM_REDUCE_CONV) in
"###, 1),
    (r###"    let word_factor_num k_t =
      if aconv k_t `val (word 1594163068045332025:int64)` then
        Some (1594163068045332025, true)
      else if aconv k_t `val (word 4294967305:int64)` then
        Some (4294967305, true)
      else
        try Some (dest_small_numeral k_t, false) with _ -> None in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1594163068045332025 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 4294967305 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let th' = if needrw then
                         let rw = if kind = 1 then VW_M else VW_C in
                         REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, r###"    let m_val_tm = mk_comb(val_tm, m_word_tm) in
    let c_val_tm = mk_comb(val_tm, c_word_tm) in
    let word_factor_num k_t =
      if aconv k_t m_val_tm then Some (1, true)
      else if aconv k_t c_val_tm then Some (2, true)
      else Some (0, false) in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 2 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let rw = if kind = 1 then VW_M else VW_C in
                     let th' = if needrw then REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, 1),
    (r###"    let pin_specs =
      [("mullo_s18","mullo_s172","mullo_s173");
       ("sum_s176","mullo_s191","mullo_s192");
       ("sum_s195","mullo_s208","mullo_s209");
       ("sum_s212","mullo_s223","mullo_s224")] in
"###, r###"    let pin_specs =
      [("mullo_s26","mullo_s624","mullo_s625");
       ("sum_s628","mullo_s655","mullo_s656");
       ("sum_s659","mullo_s684","mullo_s685");
       ("sum_s688","mullo_s711","mullo_s712");
       ("sum_s715","mullo_s736","mullo_s737");
       ("sum_s740","mullo_s759","mullo_s760");
       ("sum_s763","mullo_s780","mullo_s781");
       ("sum_s784","mullo_s799","mullo_s800")] in
"###, 1),
    (r###"        let inst = SPECL [`1594163068045332025`; `4294967305`; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD] in"###, r###"        let inst = SPECL [m_num_tm; c_num_tm; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD_W] in"###, 1),
    (r###"    let low_specs =
      [("sum_s175","mullo_s18","mullo_s173");
       ("sum_s194","sum_s176","mullo_s192");
       ("sum_s211","sum_s195","mullo_s209");
       ("sum_s226","sum_s212","mullo_s224")] in
"###, r###"    let low_specs =
      [("sum_s627","mullo_s26","mullo_s625");
       ("sum_s658","sum_s628","mullo_s656");
       ("sum_s687","sum_s659","mullo_s685");
       ("sum_s714","sum_s688","mullo_s712");
       ("sum_s739","sum_s715","mullo_s737");
       ("sum_s762","sum_s740","mullo_s760");
       ("sum_s783","sum_s763","mullo_s781");
       ("sum_s802","sum_s784","mullo_s800")] in
"###, 1),
    (r###"    let nl = 4 in"###, r###"    let nl = 8 in"###, 1),
    (r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967305")) in"###, r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967313")) in"###, 1),
    (r###"    let pnum = npow bnum nl -/ num_of_string "4294967305" in"###, r###"    let pnum = npow bnum nl -/ num_of_string "4294967313" in"###, 1),
    (r###"      let nB = `(18446744073709551616:num)` in
      let nB2 = `(340282366920938463463374607431768211456:num)` in
      let nB3 = `(6277101735386680763835789423207666416102355444464034512896:num)` in
      let nR = `(115792089237316195423570985008687907853269984665640564039457584007913129639936:num)` in
      let nC = `(4294967305:num)` in
      let wsum4 a0 a1 a2 a3 =
        nadd a0 (nadd (nmul nB a1) (nadd (nmul nB2 a2) (nmul nB3 a3))) in
"###, r###"      let nB1 = mk_numeral (num_of_string "18446744073709551616") in
      let nB2 = mk_numeral (num_of_string "340282366920938463463374607431768211456") in
      let nB3 = mk_numeral (num_of_string "6277101735386680763835789423207666416102355444464034512896") in
      let nB4 = mk_numeral (num_of_string "115792089237316195423570985008687907853269984665640564039457584007913129639936") in
      let nB5 = mk_numeral (num_of_string "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576") in
      let nB6 = mk_numeral (num_of_string "39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816") in
      let nB7 = mk_numeral (num_of_string "726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656") in
      let nR = mk_numeral (num_of_string "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096") in
      let nC = mk_numeral (num_of_string "4294967313") in
      let wsumN a0 a1 a2 a3 a4 a5 a6 a7 =
        nadd a0 (nadd (nmul nB1 a1) (nadd (nmul nB2 a2) (nadd (nmul nB3 a3) (nadd (nmul nB4 a4) (nadd (nmul nB5 a5) (nadd (nmul nB6 a6) ((nmul nB7 a7)))))))) in
"###, 1),
    (r###"      let c_real = `(&4294967305:real)` in"###, r###"      let c_real = `(&4294967313:real)` in"###, 1),
    (r###"(try MATCH_MP MONT_CELL_REAL_NUM th"###, r###"(try MATCH_MP MONT_CELL_REAL_NUM_GEN th"###, 1),
    (r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM th"###, r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM_GEN th"###, 1),
    (r###"      let rnames = ["sum_s227";"sum_s228";"sum_s229";"sum_s232"] in
      let snames = ["sum_s236";"sum_s237";"sum_s238";"sum_s239"] in
      let cnames = ["carry_s236";"carry_s237";"carry_s238";"carry_s239"] in
"###, r###"      let rnames = ["sum_s803";"sum_s804";"sum_s805";"sum_s806";"sum_s807";"sum_s808";"sum_s809";"sum_s812"] in
      let snames = ["sum_s816";"sum_s817";"sum_s818";"sum_s819";"sum_s820";"sum_s821";"sum_s822";"sum_s823"] in
      let cnames = ["carry_s816";"carry_s817";"carry_s818";"carry_s819";"carry_s820";"carry_s821";"carry_s822";"carry_s823"] in
"###, 1),
    (r###"MONT_TEL_ADD in"###, r###"MONT_TEL_ADD_N8 in"###, 1),
    (r###"MONT_TEL_PROD in"###, r###"MONT_TEL_PROD_N8 in"###, 1),
    (r###"      let qnames = ["mullo_s172";"mullo_s191";"mullo_s208";"mullo_s223"] in
      let hnames = ["mulhi_s173";"mulhi_s192";"mulhi_s209";"mulhi_s224"] in
      let lnames = ["mullo_s173";"mullo_s192";"mullo_s209";"mullo_s224"] in
"###, r###"      let qnames = ["mullo_s624";"mullo_s655";"mullo_s684";"mullo_s711";"mullo_s736";"mullo_s759";"mullo_s780";"mullo_s799"] in
      let hnames = ["mulhi_s625";"mulhi_s656";"mulhi_s685";"mulhi_s712";"mulhi_s737";"mulhi_s760";"mulhi_s781";"mulhi_s800"] in
      let lnames = ["mullo_s625";"mullo_s656";"mullo_s685";"mullo_s712";"mullo_s737";"mullo_s760";"mullo_s781";"mullo_s800"] in
"###, 1),
    (r###"      let p64 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let p128 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let p192 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let p256 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let rec_num = REWRITE_RULE[p64;p128;p192;p256; GSYM SUM4_WORDLIST] rec_num0 in
"###, r###"      let pw1 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let pw2 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let pw3 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let pw4 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let pw5 = ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576` in
      let pw6 = ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816` in
      let pw7 = ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656` in
      let pw8 = ARITH_RULE `2 EXP 512 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096` in
      let rec_num = REWRITE_RULE[pw1;pw2;pw3;pw4;pw5;pw6;pw7;pw8; GSYM WEIGHTED_WORDLIST_N8] rec_num0 in
"###, 1),
    (r###"      let q_t = wsum4 (nv "mullo_s172") (nv "mullo_s191") (nv "mullo_s208") (nv "mullo_s223") in
      let h_t = wsum4 (nv "mulhi_s173") (nv "mulhi_s192") (nv "mulhi_s209") (nv "mulhi_s224") in
      let l_t = wsum4 (nv "mullo_s173") (nv "mullo_s192") (nv "mullo_s209") (nv "mullo_s224") in
      let rlow_t = wsum4 (nv "sum_s227") (nv "sum_s228") (nv "sum_s229") (nv "sum_s232") in
      let sval_t = wsum4 (nv "sum_s236") (nv "sum_s237") (nv "sum_s238") (nv "sum_s239") in
      let s_t = nv "sum_s235" in
      let tv_t = nadd (nv "sum_s227")
          (nadd (nmul nB (nv "sum_s228"))
            (nadd (nmul nB2 (nv "sum_s229"))
              (nadd (nmul nB3 (nv "sum_s232")) (nmul nR s_t)))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM4_WORD_LT_R in
"###, r###"      let q_t = wsumN (nv "mullo_s624") (nv "mullo_s655") (nv "mullo_s684") (nv "mullo_s711") (nv "mullo_s736") (nv "mullo_s759") (nv "mullo_s780") (nv "mullo_s799") in
      let h_t = wsumN (nv "mulhi_s625") (nv "mulhi_s656") (nv "mulhi_s685") (nv "mulhi_s712") (nv "mulhi_s737") (nv "mulhi_s760") (nv "mulhi_s781") (nv "mulhi_s800") in
      let l_t = wsumN (nv "mullo_s625") (nv "mullo_s656") (nv "mullo_s685") (nv "mullo_s712") (nv "mullo_s737") (nv "mullo_s760") (nv "mullo_s781") (nv "mullo_s800") in
      let rlow_t = wsumN (nv "sum_s803") (nv "sum_s804") (nv "sum_s805") (nv "sum_s806") (nv "sum_s807") (nv "sum_s808") (nv "sum_s809") (nv "sum_s812") in
      let sval_t = wsumN (nv "sum_s816") (nv "sum_s817") (nv "sum_s818") (nv "sum_s819") (nv "sum_s820") (nv "sum_s821") (nv "sum_s822") (nv "sum_s823") in
      let s_t = nv "sum_s815" in
      let tv_t = (nadd (nv "sum_s803") (nadd (nmul nB1 (nv "sum_s804")) (nadd (nmul nB2 (nv "sum_s805")) (nadd (nmul nB3 (nv "sum_s806")) (nadd (nmul nB4 (nv "sum_s807")) (nadd (nmul nB5 (nv "sum_s808")) (nadd (nmul nB6 (nv "sum_s809")) (nadd (nmul nB7 (nv "sum_s812")) (nmul nR s_t))))))))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT_N8 in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM_WORD_LT_R_N8 in
"###, 1),
    (r###"        find_terms (fun x -> aconv x `p_dev_n4`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n4; p256] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC in"###, r###"        find_terms (fun x -> aconv x `p_dev_n8`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n8; pw8] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC_N8 in"###, 1),
    (r###"      let c_t = nb "carry_s239" in
      let c_le1 = SPEC (bv "carry_s239") BITVAL_BOUND in"###, r###"      let c_t = nb "carry_s823" in
      let c_le1 = SPEC (bv "carry_s823") BITVAL_BOUND in"###, 1),
    (r###"        has_name "carry_s242" tm && has_name "sum_s242" tm && has_name "carry_s239" tm) ths in"###, r###"        has_name "carry_s826" tm && has_name "sum_s826" tm && has_name "carry_s823" tm) ths in"###, 1),
    (r###"      let mask_w = wv "sum_s242" in
      let cond_inst = SPECL [wv "sum_s235"; bv "carry_s239"; cond_w] MONT_COND_SPEC in"###, r###"      let mask_w = wv "sum_s826" in
      let cond_inst = SPECL [wv "sum_s815"; bv "carry_s823"; cond_w] MONT_COND_SPEC in"###, 1),
    (r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s242"] MONT_MASK_EQ in"###, r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s826"] MONT_MASK_EQ in"###, 1),
    (r###"      let sel_inst = SPECL
        [wv "sum_s236"; wv "sum_s237"; wv "sum_s238"; wv "sum_s239";
         wv "sum_s227"; wv "sum_s228"; wv "sum_s229"; wv "sum_s232";
         cond_w; mask_w] MONT_SELECT_SUM in
"###, r###"      let sel_inst = SPECL
        [wv "sum_s816";
         wv "sum_s817";
         wv "sum_s818";
         wv "sum_s819";
         wv "sum_s820";
         wv "sum_s821";
         wv "sum_s822";
         wv "sum_s823";
         wv "sum_s803";
         wv "sum_s804";
         wv "sum_s805";
         wv "sum_s806";
         wv "sum_s807";
         wv "sum_s808";
         wv "sum_s809";
         wv "sum_s812";
         cond_w; mask_w] MONT_SELECT_SUM_N8 in
"###, 1),
    (r###"MONT_CORRECTION_N4 in"###, r###"MONT_CORRECTION_N8 in"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,8) s0`"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,8) s0`"###, 1),
    (r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256)"###, r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N8_EXEC (1--854) (1--854)"###, 1),
    (r###"   (let rec_eq_tm = `&(a * b + 2 EXP 256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
     &(2 EXP 256 *
       (val(sum_s227:int64) + 2 EXP 64 * val(sum_s228:int64) + 2 EXP 128 * val(sum_s229:int64) + 2 EXP 192 * val(sum_s232:int64) + 2 EXP 256 * val(sum_s235:int64)) +
       (2 EXP 64 * (val(mulhi_s173:int64) + 2 EXP 64 * val(mulhi_s192:int64) + 2 EXP 128 * val(mulhi_s209:int64) + 2 EXP 192 * val(mulhi_s224:int64)) + (val(mullo_s173:int64) + 2 EXP 64 * val(mullo_s192:int64) + 2 EXP 128 * val(mullo_s209:int64) + 2 EXP 192 * val(mullo_s224:int64))))` in
"###, r###"   (let rec_eq_tm = `&(a * b + 2 EXP 512 * bignum_of_wordlist[mullo_s624;mullo_s655;mullo_s684;mullo_s711;mullo_s736;mullo_s759;mullo_s780;mullo_s799]) =
      &(2 EXP 512 *
        (val(sum_s803:int64) + 2 EXP 64 * val(sum_s804:int64) + 2 EXP 128 * val(sum_s805:int64) + 2 EXP 192 * val(sum_s806:int64) + 2 EXP 256 * val(sum_s807:int64) + 2 EXP 320 * val(sum_s808:int64) + 2 EXP 384 * val(sum_s809:int64) + 2 EXP 448 * val(sum_s812:int64) + 2 EXP 512 * val(sum_s815:int64)) +
        (2 EXP 64 * (val(mulhi_s625:int64) + 2 EXP 64 * val(mulhi_s656:int64) + 2 EXP 128 * val(mulhi_s685:int64) + 2 EXP 192 * val(mulhi_s712:int64) + 2 EXP 256 * val(mulhi_s737:int64) + 2 EXP 320 * val(mulhi_s760:int64) + 2 EXP 384 * val(mulhi_s781:int64) + 2 EXP 448 * val(mulhi_s800:int64)) + (val(mullo_s625:int64) + 2 EXP 64 * val(mullo_s656:int64) + 2 EXP 128 * val(mullo_s685:int64) + 2 EXP 192 * val(mullo_s712:int64) + 2 EXP 256 * val(mullo_s737:int64) + 2 EXP 320 * val(mullo_s760:int64) + 2 EXP 384 * val(mullo_s781:int64) + 2 EXP 448 * val(mullo_s800:int64))))` in
"###, 1),
    (r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
        REWRITE_TAC[p1;p2;p3;p4] THEN
        REWRITE_TAC[prod4] THEN"###, r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n8] THEN
        REWRITE_TAC[p1;p2;p3;p4;p5;p6;p7;p8] THEN
        REWRITE_TAC[prod8] THEN"###, 1),
    (r###"       (REWRITE_TAC[p_dev_n4;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          GSYM MULT_ASSOC] THEN
"###, r###"       (REWRITE_TAC[p_dev_n8;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576`;
          ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816`;
          ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656`;
          ARITH_RULE `2 EXP 512 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096`;
          GSYM MULT_ASSOC] THEN
"###, 1),
];

pub const BASE_REPLACEMENTS_9: &[(&str, &str, usize)] = &[
    (r###"  let VW_M = prove(`val (word 1594163068045332025:int64) = 1594163068045332025`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967305:int64) = 4294967305`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
"###, r###"  let VW_M = prove(`val (word 9555515628197759515:int64) = 9555515628197759515`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let VW_C = prove(`val (word 4294967315:int64) = 4294967315`,
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ARITH_TAC) in
  let m_word_tm = `word 9555515628197759515:int64` in
  let c_word_tm = `word 4294967315:int64` in
  let m_num_tm = mk_numeral (num_of_string "9555515628197759515") in
  let c_num_tm = mk_numeral (num_of_string "4294967315") in
  let PINMOD_W = prove(`(9555515628197759515 * 4294967315) MOD 2 EXP 64 = 1`,
      CONV_TAC NUM_REDUCE_CONV) in
"###, 1),
    (r###"    let word_factor_num k_t =
      if aconv k_t `val (word 1594163068045332025:int64)` then
        Some (1594163068045332025, true)
      else if aconv k_t `val (word 4294967305:int64)` then
        Some (4294967305, true)
      else
        try Some (dest_small_numeral k_t, false) with _ -> None in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1594163068045332025 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 4294967305 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let th' = if needrw then
                         let rw = if kind = 1 then VW_M else VW_C in
                         REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, r###"    let m_val_tm = mk_comb(val_tm, m_word_tm) in
    let c_val_tm = mk_comb(val_tm, c_word_tm) in
    let word_factor_num k_t =
      if aconv k_t m_val_tm then Some (1, true)
      else if aconv k_t c_val_tm then Some (2, true)
      else Some (0, false) in
    let find_pin_fact kind tname lname qname =
      let cands = List.filter_map (fun th ->
        try
          let (le,re) = dest_eq(concl th) in
          match m_word_app le with
          | Some arg ->
              let (a_t,k_t) = dest_binop num_mul_tm arg in
              (match (word_factor_num k_t, m_nval a_t, m_wordvar re) with
               | (Some (kw,needrw), Some w1, Some w2) ->
                   if (kind = 1 && kw = 1 &&
                       fst(dest_var w1) = tname && fst(dest_var w2) = lname) ||
                      (kind = 2 && kw = 2 &&
                       fst(dest_var w1) = lname && fst(dest_var w2) = qname)
                   then
                     let rw = if kind = 1 then VW_M else VW_C in
                     let th' = if needrw then REWRITE_RULE[rw] th else th in
                     Some (th',w1,w2)
                   else None
               | _ -> None)
          | None -> None
        with _ -> None) ths in
      match cands with
      | x::_ -> x
      | [] -> failwith ("no pin fact " ^ tname ^ " " ^ lname) in
"###, 1),
    (r###"    let pin_specs =
      [("mullo_s18","mullo_s172","mullo_s173");
       ("sum_s176","mullo_s191","mullo_s192");
       ("sum_s195","mullo_s208","mullo_s209");
       ("sum_s212","mullo_s223","mullo_s224")] in
"###, r###"    let pin_specs =
      [("mullo_s28","mullo_s782","mullo_s783");
       ("sum_s786","mullo_s816","mullo_s817");
       ("sum_s820","mullo_s848","mullo_s849");
       ("sum_s852","mullo_s878","mullo_s879");
       ("sum_s882","mullo_s906","mullo_s907");
       ("sum_s910","mullo_s932","mullo_s933");
       ("sum_s936","mullo_s956","mullo_s957");
       ("sum_s960","mullo_s978","mullo_s979");
       ("sum_s982","mullo_s998","mullo_s999")] in
"###, 1),
    (r###"        let inst = SPECL [`1594163068045332025`; `4294967305`; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD] in"###, r###"        let inst = SPECL [m_num_tm; c_num_tm; t; l; q] MONT_PIN in
        let prem = end_itlist CONJ [th1; th2; PINMOD_W] in"###, 1),
    (r###"    let low_specs =
      [("sum_s175","mullo_s18","mullo_s173");
       ("sum_s194","sum_s176","mullo_s192");
       ("sum_s211","sum_s195","mullo_s209");
       ("sum_s226","sum_s212","mullo_s224")] in
"###, r###"    let low_specs =
      [("sum_s785","mullo_s28","mullo_s783");
       ("sum_s819","sum_s786","mullo_s817");
       ("sum_s851","sum_s820","mullo_s849");
       ("sum_s881","sum_s852","mullo_s879");
       ("sum_s909","sum_s882","mullo_s907");
       ("sum_s935","sum_s910","mullo_s933");
       ("sum_s959","sum_s936","mullo_s957");
       ("sum_s981","sum_s960","mullo_s979");
       ("sum_s1001","sum_s982","mullo_s999")] in
"###, 1),
    (r###"    let nl = 4 in"###, r###"    let nl = 9 in"###, 1),
    (r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967305")) in"###, r###"    let tC = mk_comb(r_of_num_tm, mk_numeral (num_of_string "4294967315")) in"###, 1),
    (r###"    let pnum = npow bnum nl -/ num_of_string "4294967305" in"###, r###"    let pnum = npow bnum nl -/ num_of_string "4294967315" in"###, 1),
    (r###"      let nB = `(18446744073709551616:num)` in
      let nB2 = `(340282366920938463463374607431768211456:num)` in
      let nB3 = `(6277101735386680763835789423207666416102355444464034512896:num)` in
      let nR = `(115792089237316195423570985008687907853269984665640564039457584007913129639936:num)` in
      let nC = `(4294967305:num)` in
      let wsum4 a0 a1 a2 a3 =
        nadd a0 (nadd (nmul nB a1) (nadd (nmul nB2 a2) (nmul nB3 a3))) in
"###, r###"      let nB1 = mk_numeral (num_of_string "18446744073709551616") in
      let nB2 = mk_numeral (num_of_string "340282366920938463463374607431768211456") in
      let nB3 = mk_numeral (num_of_string "6277101735386680763835789423207666416102355444464034512896") in
      let nB4 = mk_numeral (num_of_string "115792089237316195423570985008687907853269984665640564039457584007913129639936") in
      let nB5 = mk_numeral (num_of_string "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576") in
      let nB6 = mk_numeral (num_of_string "39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816") in
      let nB7 = mk_numeral (num_of_string "726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656") in
      let nB8 = mk_numeral (num_of_string "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096") in
      let nR = mk_numeral (num_of_string "247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136") in
      let nC = mk_numeral (num_of_string "4294967315") in
      let wsumN a0 a1 a2 a3 a4 a5 a6 a7 a8 =
        nadd a0 (nadd (nmul nB1 a1) (nadd (nmul nB2 a2) (nadd (nmul nB3 a3) (nadd (nmul nB4 a4) (nadd (nmul nB5 a5) (nadd (nmul nB6 a6) (nadd (nmul nB7 a7) ((nmul nB8 a8))))))))) in
"###, 1),
    (r###"      let c_real = `(&4294967305:real)` in"###, r###"      let c_real = `(&4294967315:real)` in"###, 1),
    (r###"(try MATCH_MP MONT_CELL_REAL_NUM th"###, r###"(try MATCH_MP MONT_CELL_REAL_NUM_GEN th"###, 1),
    (r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM th"###, r###"(try if isc then MATCH_MP MONT_ADD_C_REAL_NUM_GEN th"###, 1),
    (r###"      let rnames = ["sum_s227";"sum_s228";"sum_s229";"sum_s232"] in
      let snames = ["sum_s236";"sum_s237";"sum_s238";"sum_s239"] in
      let cnames = ["carry_s236";"carry_s237";"carry_s238";"carry_s239"] in
"###, r###"      let rnames = ["sum_s1002";"sum_s1003";"sum_s1004";"sum_s1005";"sum_s1006";"sum_s1007";"sum_s1008";"sum_s1009";"sum_s1012"] in
      let snames = ["sum_s1016";"sum_s1017";"sum_s1018";"sum_s1019";"sum_s1020";"sum_s1021";"sum_s1022";"sum_s1023";"sum_s1024"] in
      let cnames = ["carry_s1016";"carry_s1017";"carry_s1018";"carry_s1019";"carry_s1020";"carry_s1021";"carry_s1022";"carry_s1023";"carry_s1024"] in
"###, 1),
    (r###"MONT_TEL_ADD in"###, r###"MONT_TEL_ADD_N9 in"###, 1),
    (r###"MONT_TEL_PROD in"###, r###"MONT_TEL_PROD_N9 in"###, 1),
    (r###"      let qnames = ["mullo_s172";"mullo_s191";"mullo_s208";"mullo_s223"] in
      let hnames = ["mulhi_s173";"mulhi_s192";"mulhi_s209";"mulhi_s224"] in
      let lnames = ["mullo_s173";"mullo_s192";"mullo_s209";"mullo_s224"] in
"###, r###"      let qnames = ["mullo_s782";"mullo_s816";"mullo_s848";"mullo_s878";"mullo_s906";"mullo_s932";"mullo_s956";"mullo_s978";"mullo_s998"] in
      let hnames = ["mulhi_s783";"mulhi_s817";"mulhi_s849";"mulhi_s879";"mulhi_s907";"mulhi_s933";"mulhi_s957";"mulhi_s979";"mulhi_s999"] in
      let lnames = ["mullo_s783";"mullo_s817";"mullo_s849";"mullo_s879";"mullo_s907";"mullo_s933";"mullo_s957";"mullo_s979";"mullo_s999"] in
"###, 1),
    (r###"      let p64 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let p128 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let p192 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let p256 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let rec_num = REWRITE_RULE[p64;p128;p192;p256; GSYM SUM4_WORDLIST] rec_num0 in
"###, r###"      let pw1 = ARITH_RULE `2 EXP 64 = 18446744073709551616` in
      let pw2 = ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456` in
      let pw3 = ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896` in
      let pw4 = ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936` in
      let pw5 = ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576` in
      let pw6 = ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816` in
      let pw7 = ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656` in
      let pw8 = ARITH_RULE `2 EXP 512 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096` in
      let pw9 = ARITH_RULE `2 EXP 576 = 247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136` in
      let rec_num = REWRITE_RULE[pw1;pw2;pw3;pw4;pw5;pw6;pw7;pw8;pw9; GSYM WEIGHTED_WORDLIST_N9] rec_num0 in
"###, 1),
    (r###"      let q_t = wsum4 (nv "mullo_s172") (nv "mullo_s191") (nv "mullo_s208") (nv "mullo_s223") in
      let h_t = wsum4 (nv "mulhi_s173") (nv "mulhi_s192") (nv "mulhi_s209") (nv "mulhi_s224") in
      let l_t = wsum4 (nv "mullo_s173") (nv "mullo_s192") (nv "mullo_s209") (nv "mullo_s224") in
      let rlow_t = wsum4 (nv "sum_s227") (nv "sum_s228") (nv "sum_s229") (nv "sum_s232") in
      let sval_t = wsum4 (nv "sum_s236") (nv "sum_s237") (nv "sum_s238") (nv "sum_s239") in
      let s_t = nv "sum_s235" in
      let tv_t = nadd (nv "sum_s227")
          (nadd (nmul nB (nv "sum_s228"))
            (nadd (nmul nB2 (nv "sum_s229"))
              (nadd (nmul nB3 (nv "sum_s232")) (nmul nR s_t)))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM4_WORD_LT_R in
"###, r###"      let q_t = wsumN (nv "mullo_s782") (nv "mullo_s816") (nv "mullo_s848") (nv "mullo_s878") (nv "mullo_s906") (nv "mullo_s932") (nv "mullo_s956") (nv "mullo_s978") (nv "mullo_s998") in
      let h_t = wsumN (nv "mulhi_s783") (nv "mulhi_s817") (nv "mulhi_s849") (nv "mulhi_s879") (nv "mulhi_s907") (nv "mulhi_s933") (nv "mulhi_s957") (nv "mulhi_s979") (nv "mulhi_s999") in
      let l_t = wsumN (nv "mullo_s783") (nv "mullo_s817") (nv "mullo_s849") (nv "mullo_s879") (nv "mullo_s907") (nv "mullo_s933") (nv "mullo_s957") (nv "mullo_s979") (nv "mullo_s999") in
      let rlow_t = wsumN (nv "sum_s1002") (nv "sum_s1003") (nv "sum_s1004") (nv "sum_s1005") (nv "sum_s1006") (nv "sum_s1007") (nv "sum_s1008") (nv "sum_s1009") (nv "sum_s1012") in
      let sval_t = wsumN (nv "sum_s1016") (nv "sum_s1017") (nv "sum_s1018") (nv "sum_s1019") (nv "sum_s1020") (nv "sum_s1021") (nv "sum_s1022") (nv "sum_s1023") (nv "sum_s1024") in
      let s_t = nv "sum_s1015" in
      let tv_t = (nadd (nv "sum_s1002") (nadd (nmul nB1 (nv "sum_s1003")) (nadd (nmul nB2 (nv "sum_s1004")) (nadd (nmul nB3 (nv "sum_s1005")) (nadd (nmul nB4 (nv "sum_s1006")) (nadd (nmul nB5 (nv "sum_s1007")) (nadd (nmul nB6 (nv "sum_s1008")) (nadd (nmul nB7 (nv "sum_s1009")) (nadd (nmul nB8 (nv "sum_s1012")) (nmul nR s_t)))))))))) in
      let ab_t = nmul (mk_var("a",`:num`)) (mk_var("b",`:num`)) in
      let eq_inst = SPECL [ab_t; q_t; tv_t; h_t; l_t] MONT_EQ_TO_MONT_N9 in
      let mont_eq = (try mp_hyps eq_inst [rec_num; tel_prod_th]
                     with _ -> failwith "correction: mont_eq apply") in
      let sum4_lt_l ns = SPECL (List.map wv ns) SUM_WORD_LT_R_N9 in
"###, 1),
    (r###"        find_terms (fun x -> aconv x `p_dev_n4`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n4; p256] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC in"###, r###"        find_terms (fun x -> aconv x `p_dev_n9`) (concl th) <> []) ths in
      let ab_le = REWRITE_RULE[p_dev_n9; pw9] f277 in
      let tv_eq = SPECL (List.map nv rnames @ [s_t]) MONT_TV_REASSOC_N9 in"###, 1),
    (r###"      let c_t = nb "carry_s239" in
      let c_le1 = SPEC (bv "carry_s239") BITVAL_BOUND in"###, r###"      let c_t = nb "carry_s1024" in
      let c_le1 = SPEC (bv "carry_s1024") BITVAL_BOUND in"###, 1),
    (r###"        has_name "carry_s242" tm && has_name "sum_s242" tm && has_name "carry_s239" tm) ths in"###, r###"        has_name "carry_s1027" tm && has_name "sum_s1027" tm && has_name "carry_s1024" tm) ths in"###, 1),
    (r###"      let mask_w = wv "sum_s242" in
      let cond_inst = SPECL [wv "sum_s235"; bv "carry_s239"; cond_w] MONT_COND_SPEC in"###, r###"      let mask_w = wv "sum_s1027" in
      let cond_inst = SPECL [wv "sum_s1015"; bv "carry_s1024"; cond_w] MONT_COND_SPEC in"###, 1),
    (r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s242"] MONT_MASK_EQ in"###, r###"      let mask_inst = SPECL [mask_w; cond_w; bv "carry_s1027"] MONT_MASK_EQ in"###, 1),
    (r###"      let sel_inst = SPECL
        [wv "sum_s236"; wv "sum_s237"; wv "sum_s238"; wv "sum_s239";
         wv "sum_s227"; wv "sum_s228"; wv "sum_s229"; wv "sum_s232";
         cond_w; mask_w] MONT_SELECT_SUM in
"###, r###"      let sel_inst = SPECL
        [wv "sum_s1016";
         wv "sum_s1017";
         wv "sum_s1018";
         wv "sum_s1019";
         wv "sum_s1020";
         wv "sum_s1021";
         wv "sum_s1022";
         wv "sum_s1023";
         wv "sum_s1024";
         wv "sum_s1002";
         wv "sum_s1003";
         wv "sum_s1004";
         wv "sum_s1005";
         wv "sum_s1006";
         wv "sum_s1007";
         wv "sum_s1008";
         wv "sum_s1009";
         wv "sum_s1012";
         cond_w; mask_w] MONT_SELECT_SUM_N9 in
"###, 1),
    (r###"MONT_CORRECTION_N4 in"###, r###"MONT_CORRECTION_N9 in"###, 1),
    (r###"    (* boundary / complement / word-bitval *)
    let all_terms = List.concat (List.map (fun th ->
        find_terms (fun _ -> true) (concl th)) ths) in
    let uniq_add acc th =
      if exists (fun h -> aconv (concl h) (concl th)) acc then acc else acc @ [th] in
    let bd_pat = `&(bitval (2 EXP 64 <= val (w:int64) + 0))` in
    let bnds = List.fold_left (fun acc t ->
      try let i = term_match [] bd_pat t in
          let w = ilookup `w:int64` i in
          uniq_add acc (SPEC w BOUNDARY_ZERO)
      with _ -> acc) [] all_terms in
    let comp_pat = `&(bitval (~ (b:bool)))` in
    let comps = List.fold_left (fun acc t ->
      try let i = term_match [] comp_pat t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b BITVAL_NOT_REAL)
      with _ -> acc) [] all_terms in
    let wv1 = `&(val (word (bitval (b:bool))))` in
    let wv2 = `&(val (word (0 + bitval (b:bool))))` in
    let wvbs = List.fold_left (fun acc t ->
      try let i = term_match [] wv1 t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b WORD_VAL_BITVAL)
      with _ ->
      try let i = term_match [] wv2 t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b WORD_VAL_BITVAL0)
      with _ -> acc) [] all_terms in
"###, r###"    (* boundary / complement / word-bitval *)
    let uniq_add acc th =
      if exists (fun h -> aconv (concl h) (concl th)) acc then acc else acc @ [th] in
    let bd_pat = `&(bitval (2 EXP 64 <= val (w:int64) + 0))` in
    let comp_pat = `&(bitval (~ (b:bool)))` in
    let wv1 = `&(val (word (bitval (b:bool))))` in
    let wv2 = `&(val (word (0 + bitval (b:bool))))` in
    let bnds_r = ref [] and comps_r = ref [] and wvbs_r = ref [] in
    List.iter (fun th ->
      List.iter (fun t ->
        (try let i = term_match [] bd_pat t in
             let w = ilookup `w:int64` i in
             bnds_r := uniq_add !bnds_r (SPEC w BOUNDARY_ZERO)
         with _ -> ());
        (try let i = term_match [] comp_pat t in
             let b = ilookup `b:bool` i in
             comps_r := uniq_add !comps_r (SPEC b BITVAL_NOT_REAL)
         with _ -> ());
        (try let i = term_match [] wv1 t in
             let b = ilookup `b:bool` i in
             wvbs_r := uniq_add !wvbs_r (SPEC b WORD_VAL_BITVAL)
         with _ ->
         try let i = term_match [] wv2 t in
             let b = ilookup `b:bool` i in
             wvbs_r := uniq_add !wvbs_r (SPEC b WORD_VAL_BITVAL0)
         with _ -> ())
      ) (find_terms (fun _ -> true) (concl th))
    ) ths;
    let bnds = !bnds_r in
    let comps = !comps_r in
    let wvbs = !wvbs_r in
"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,9) s0`"###, 1),
    (r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0`"###, r###"BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,9) s0`"###, 1),
    (r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256)"###, r###"ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N9_EXEC (1--1059) (1--1059)"###, 1),
    (r###"   (let rec_eq_tm = `&(a * b + 2 EXP 256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
     &(2 EXP 256 *
       (val(sum_s227:int64) + 2 EXP 64 * val(sum_s228:int64) + 2 EXP 128 * val(sum_s229:int64) + 2 EXP 192 * val(sum_s232:int64) + 2 EXP 256 * val(sum_s235:int64)) +
       (2 EXP 64 * (val(mulhi_s173:int64) + 2 EXP 64 * val(mulhi_s192:int64) + 2 EXP 128 * val(mulhi_s209:int64) + 2 EXP 192 * val(mulhi_s224:int64)) + (val(mullo_s173:int64) + 2 EXP 64 * val(mullo_s192:int64) + 2 EXP 128 * val(mullo_s209:int64) + 2 EXP 192 * val(mullo_s224:int64))))` in
"###, r###"   (let rec_eq_tm = `&(a * b + 2 EXP 576 * bignum_of_wordlist[mullo_s782;mullo_s816;mullo_s848;mullo_s878;mullo_s906;mullo_s932;mullo_s956;mullo_s978;mullo_s998]) =
      &(2 EXP 576 *
        (val(sum_s1002:int64) + 2 EXP 64 * val(sum_s1003:int64) + 2 EXP 128 * val(sum_s1004:int64) + 2 EXP 192 * val(sum_s1005:int64) + 2 EXP 256 * val(sum_s1006:int64) + 2 EXP 320 * val(sum_s1007:int64) + 2 EXP 384 * val(sum_s1008:int64) + 2 EXP 448 * val(sum_s1009:int64) + 2 EXP 512 * val(sum_s1012:int64) + 2 EXP 576 * val(sum_s1015:int64)) +
        (2 EXP 64 * (val(mulhi_s783:int64) + 2 EXP 64 * val(mulhi_s817:int64) + 2 EXP 128 * val(mulhi_s849:int64) + 2 EXP 192 * val(mulhi_s879:int64) + 2 EXP 256 * val(mulhi_s907:int64) + 2 EXP 320 * val(mulhi_s933:int64) + 2 EXP 384 * val(mulhi_s957:int64) + 2 EXP 448 * val(mulhi_s979:int64) + 2 EXP 512 * val(mulhi_s999:int64)) + (val(mullo_s783:int64) + 2 EXP 64 * val(mullo_s817:int64) + 2 EXP 128 * val(mullo_s849:int64) + 2 EXP 192 * val(mullo_s879:int64) + 2 EXP 256 * val(mullo_s907:int64) + 2 EXP 320 * val(mullo_s933:int64) + 2 EXP 384 * val(mullo_s957:int64) + 2 EXP 448 * val(mullo_s979:int64) + 2 EXP 512 * val(mullo_s999:int64))))` in
"###, 1),
    (r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
        REWRITE_TAC[p1;p2;p3;p4] THEN
        REWRITE_TAC[prod4] THEN"###, r###"REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n9] THEN
        REWRITE_TAC[p1;p2;p3;p4;p5;p6;p7;p8;p9] THEN
        REWRITE_TAC[prod9] THEN"###, 1),
    (r###"       (REWRITE_TAC[p_dev_n4;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          GSYM MULT_ASSOC] THEN
"###, r###"       (REWRITE_TAC[p_dev_n9;
          ARITH_RULE `2 EXP 64 = 18446744073709551616`;
          ARITH_RULE `2 EXP 128 = 340282366920938463463374607431768211456`;
          ARITH_RULE `2 EXP 192 = 6277101735386680763835789423207666416102355444464034512896`;
          ARITH_RULE `2 EXP 256 = 115792089237316195423570985008687907853269984665640564039457584007913129639936`;
          ARITH_RULE `2 EXP 320 = 2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576`;
          ARITH_RULE `2 EXP 384 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816`;
          ARITH_RULE `2 EXP 448 = 726838724295606890549323807888004534353641360687318060281490199180639288113397923326191050713763565560762521606266177933534601628614656`;
          ARITH_RULE `2 EXP 512 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096`;
          ARITH_RULE `2 EXP 576 = 247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136`;
          GSYM MULT_ASSOC] THEN
"###, 1),
];

pub const PROFILE_REPLACEMENTS: &[(&str, &str)] = &[
    (r###"  let saved_corr = ref None in
"###, r###"  let prof tag =
    let rss = try
      let ic = open_in "/proc/self/status" in
      let rec loop acc =
        try
          let l = input_line ic in
          if String.length l > 6 && String.sub l 0 6 = "VmRSS:" then
            acc ^ " rss_kb=" ^ String.trim (String.sub l 6 (String.length l - 6))
          else if String.length l > 6 && String.sub l 0 6 = "VmHWM:" then
            acc ^ " vmhwm_kb=" ^ String.trim (String.sub l 6 (String.length l - 6))
          else loop acc
        with End_of_file -> acc in
      let s = loop "" in close_in ic; s
    with _ -> "" in
    let g = Gc.quick_stat () in
    Printf.eprintf "PROF %s%s heap=%d live=%d top=%d minor=%.0f major=%.0f\n%!"
      tag rss g.Gc.heap_words g.Gc.live_words g.Gc.top_heap_words
      g.Gc.minor_words g.Gc.major_words in
  let rec tsz t =
    match t with
    | Comb(a,b) -> 1 + tsz a + tsz b
    | Abs(_,b) -> 1 + tsz b
    | _ -> 1 in
  let saved_corr = ref None in
  prof "tactic_entry";
"###), // prof definition
    (r###"  let derive_tac ths =
"###, r###"  let derive_tac ths =
    prof "derive_start";
    let th_sizes = List.map (fun th -> tsz (concl th) + List.length (map tsz (hyp th))) ths in
    let th_total = List.fold_left ( + ) 0 th_sizes in
    let th_max = List.fold_left max 0 th_sizes in
    Printf.eprintf "STATS_derive ths=%d concl_nodes=%d total_nodes=%d max_nodes=%d hyp_count=%d\\n%!"
      (List.length ths) (List.fold_left (fun a th -> a + tsz (concl th)) 0 ths) th_total th_max
      (List.fold_left (fun a th -> a + List.length (hyp th)) 0 ths);
"###), // derive start
    (r###"    let nths = map (REWRITE_RULE[DEV_B64_EQ]) ths in
"###, r###"    let nths = map (REWRITE_RULE[DEV_B64_EQ]) ths in
    prof "after_nths";
"###), // after nths
    (r###"    let find_unique pred what =
"###, r###"    prof "after_splits";
    let find_unique pred what =
"###), // after splits
    (r###"    (* pins *)
"###, r###"    prof "after_cells";
    (* pins *)
"###), // after cells
    (r###"    (* low zeros *)
"###, r###"    prof "after_pins";
    (* low zeros *)
"###), // after pins
    (r###"    (* boundary / complement / word-bitval *)
"###, r###"    prof "after_lows";
    (* boundary / complement / word-bitval *)
"###), // after lows
    (r###"    (* ================= T11.105.5 top-carry derivation ================= *)
"###, r###"    prof "after_bnds";
    (* ================= T11.105.5 top-carry derivation ================= *)
"###), // after bnds
    (r###"    let choose_min name cands getw =
"###, r###"    prof "before_rounds";
    let choose_min name cands getw =
"###), // before rounds
    (r###"    let rounds = List.rev !round_data in
"###, r###"    let rounds = List.rev !round_data in
    prof "after_round_data";
"###), // after round data
    (r###"    let term_bounds t =
"###, r###"    prof "after_rounds";
    let term_bounds t =
"###), // after rounds
    (r###"    let find_cell ci cj =
"###, r###"    prof "after_pcells";
    let find_cell ci cj =
"###), // after pcells
    (r###"    let match_state = ref true in
"###, r###"    prof "after_rows";
    let match_state = ref true in
"###), // after rows
    (r###"    let cth = match !cprev with Some th -> th | None -> failwith "no cumulative thm" in
"###, r###"    prof "after_prod";
    let cth = match !cprev with Some th -> th | None -> failwith "no cumulative thm" in
"###), // after prod
    (r###"    print_string ("FINAL_HYPS " ^ string_of_int (List.length final_hyps) ^ "\n");
"###, r###"    print_string ("FINAL_HYPS " ^ string_of_int (List.length final_hyps) ^ "\n");
    prof "after_final_hyps";
"###), // after final hyps
    (r###"      let find_cell qn =
"###, r###"      prof "correction_after_cell_entries";
      let find_cell qn =
"###), // correction cell entries
    (r###"      let find_add sn =
"###, r###"      prof "correction_after_add_entries";
      let find_add sn =
"###), // correction add entries
    (r###"      let corr_th = (try mp_hyps corr_inst hyps
"###, r###"      prof "correction_before_apply";
      let corr_th = (try mp_hyps corr_inst hyps
"###), // correction before apply
    (r###"      if not (aconv (concl corr_th) w) then
"###, r###"      prof "correction_done";
      if not (aconv (concl corr_th) w) then
"###), // correction done
    (r###"    saved_corr := Some (ths, top_bound_th);
    fun (asl,w) -> ACCEPT_TAC (linear_prove "final" final_hyps w) (asl,w)
"###, r###"    saved_corr := Some (ths, top_bound_th);
    prof "derive_return";
    fun (asl,w) ->
      prof "before_final_prove";
      let prof_res = linear_prove "final" final_hyps w in
      prof "after_final_prove";
      ACCEPT_TAC prof_res (asl,w)
"###), // final tactic
    (r###"  let correction_tac rec_tm =
    fun (asl,w) ->
"###, r###"  let correction_tac rec_tm =
    fun (asl,w) ->
      prof "correction_start";
"###), // correction start
    (r###"      let th = prove(form, REPEAT GEN_TAC THEN
          DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
          ASM_REAL_ARITH_TAC) in
"###, r###"      prof ("linear_begin_" ^ name);
      let th = prove(form, REPEAT GEN_TAC THEN
          DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
          ASM_REAL_ARITH_TAC) in
      prof ("linear_end_" ^ name);
"###), // linear_prove prove
];

pub const OPT_REPLACEMENTS: &[(&str, &str)] = &[
    (r###"    (* boundary / complement / word-bitval *)
    let all_terms = List.concat (List.map (fun th ->
        find_terms (fun _ -> true) (concl th)) ths) in
    let uniq_add acc th =
      if exists (fun h -> aconv (concl h) (concl th)) acc then acc else acc @ [th] in
    let bd_pat = `&(bitval (2 EXP 64 <= val (w:int64) + 0))` in
    let bnds = List.fold_left (fun acc t ->
      try let i = term_match [] bd_pat t in
          let w = ilookup `w:int64` i in
          uniq_add acc (SPEC w BOUNDARY_ZERO)
      with _ -> acc) [] all_terms in
    let comp_pat = `&(bitval (~ (b:bool)))` in
    let comps = List.fold_left (fun acc t ->
      try let i = term_match [] comp_pat t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b BITVAL_NOT_REAL)
      with _ -> acc) [] all_terms in
    let wv1 = `&(val (word (bitval (b:bool))))` in
    let wv2 = `&(val (word (0 + bitval (b:bool))))` in
    let wvbs = List.fold_left (fun acc t ->
      try let i = term_match [] wv1 t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b WORD_VAL_BITVAL)
      with _ ->
      try let i = term_match [] wv2 t in
          let b = ilookup `b:bool` i in
          uniq_add acc (SPEC b WORD_VAL_BITVAL0)
      with _ -> acc) [] all_terms in
"###, r###"    (* boundary / complement / word-bitval *)
    let uniq_add acc th =
      if exists (fun h -> aconv (concl h) (concl th)) acc then acc else acc @ [th] in
    let bd_pat = `&(bitval (2 EXP 64 <= val (w:int64) + 0))` in
    let comp_pat = `&(bitval (~ (b:bool)))` in
    let wv1 = `&(val (word (bitval (b:bool))))` in
    let wv2 = `&(val (word (0 + bitval (b:bool))))` in
    let bnds_r = ref [] and comps_r = ref [] and wvbs_r = ref [] in
    List.iter (fun th ->
      List.iter (fun t ->
        (try let i = term_match [] bd_pat t in
             let w = ilookup `w:int64` i in
             bnds_r := uniq_add !bnds_r (SPEC w BOUNDARY_ZERO)
         with _ -> ());
        (try let i = term_match [] comp_pat t in
             let b = ilookup `b:bool` i in
             comps_r := uniq_add !comps_r (SPEC b BITVAL_NOT_REAL)
         with _ -> ());
        (try let i = term_match [] wv1 t in
             let b = ilookup `b:bool` i in
             wvbs_r := uniq_add !wvbs_r (SPEC b WORD_VAL_BITVAL)
         with _ ->
         try let i = term_match [] wv2 t in
             let b = ilookup `b:bool` i in
             wvbs_r := uniq_add !wvbs_r (SPEC b WORD_VAL_BITVAL0)
         with _ -> ())
      ) (find_terms (fun _ -> true) (concl th))
    ) ths;
    let bnds = !bnds_r in
    let comps = !comps_r in
    let wvbs = !wvbs_r in
"###), // boundary lazy scan
    (r###"    let split_ths = List.map (fun (_,_,_,_,_,_,_,_,spl,_,_,_,_,_,_,_) -> spl) rounds in
"###, r###""###), // remove late split_ths
    (r###"    let rounds = List.rev !round_data in
"###, r###"    let rounds = List.rev !round_data in
    let split_ths = List.map (fun (_,_,_,_,_,_,_,_,spl,_,_,_,_,_,_,_) -> spl) rounds in
    ignore (Gc.full_major ());
"###), // early split_ths
    (r###"    let cell_derived = List.concat (List.map derive_cell splits) in
    print_string ("CELL_DERIVED " ^ string_of_int (List.length cell_derived) ^ "\n");
"###, r###"    let cell_derived_count = List.length (List.concat (List.map derive_cell splits)) in
    print_string ("CELL_DERIVED " ^ string_of_int cell_derived_count ^ "\n");
"###), // cell_derived count
    (r###"    print_string ("PINS " ^ string_of_int (List.length pins) ^ "\n");
"###, r###"    print_string ("PINS " ^ string_of_int (List.length pins) ^ "\n");
    let pin_count = List.length pins in
"###), // pin count
    (r###"    print_string ("BNDS " ^ string_of_int (List.length bnds) ^
                  " COMPS " ^ string_of_int (List.length comps) ^
                  " WVBS " ^ string_of_int (List.length wvbs) ^ "\n");
"###, r###"    print_string ("BNDS " ^ string_of_int (List.length bnds) ^
                  " COMPS " ^ string_of_int (List.length comps) ^
                  " WVBS " ^ string_of_int (List.length wvbs) ^ "\n");
    let bnd_count = List.length bnds in
    let comp_count = List.length comps in
    let wvb_count = List.length wvbs in
    ignore (Gc.full_major ());
"###), // bnds counts
    (r###"    let top_zeros = ref [] in
    let add_zero th = top_zeros := !top_zeros @ [th] in
"###, r###"    let top_zero_count = ref 0 in
    let add_zero th = ignore th; incr top_zero_count in
"###), // top zeros counter
    (r###"    print_string ("TOP_ZEROS " ^ string_of_int (List.length !top_zeros) ^ "\n");
"###, r###"    print_string ("TOP_ZEROS " ^ string_of_int !top_zero_count ^ "\n");
"###), // top zeros print
    (r###"    let top_derived = !top_zeros in
    let base_derived = cell_derived @ pins @ lows @ bnds @ comps @ wvbs @ top_derived in
    print_string ("DERIVED_TOTAL " ^ string_of_int (List.length base_derived) ^ "\n");
"###, r###"    let derived_total =
      cell_derived_count + pin_count + List.length lows + bnd_count + comp_count +
      wvb_count + !top_zero_count in
    print_string ("DERIVED_TOTAL " ^ string_of_int derived_total ^ "\n");
    ignore (Gc.full_major ());
"###), // derived total counts
    (r###"ASSUM_LIST derive_tac"###, r###"POP_ASSUM_LIST derive_tac"###), // pop assumptions
];
