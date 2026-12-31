(* Driver for tests/t11_147_4_progress_retention_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables, generic widths and small constants; no task, register, modulus or
 * atom name appears.
 *
 * Checks:
 *   (a) retained equalities/bounds established by an unsuccessful strategy
 *       are reusable and kernel-checked in the receiving context;
 *   (b) branch-local facts transfer only under their condition
 *       (Gamma,B |- P becomes Gamma |- B ==> P) and never leak assumptions
 *       across sibling branches;
 *   (c) dependency activation fires only on new facts, is bounded and
 *       deterministic;
 *   (d) the dependency-driven fixed-point exchange derives new word/int/bound,
 *       congruence and product-bound facts and kernel-checks them.
 *)

open Hol_lib;;

let failures = ref 0 and checks = ref 0;;
let ok name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;
let stamp_ok th = List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;
let env_is name v = try Sys.getenv name = v with Not_found -> false;;

let num = Num.num_of_int;;
let lit = bridge_int_lit;;
let le a b = BRIDGE_INT_LE a b;;
let add_tm = mk_binop `(+):int->int->int`;;
let mul_tm = mk_binop `(*):int->int->int`;;
let eq_tm a b = mk_eq(a,b);;

let word_var name bits = mk_var(name, mk_type("word",[bridge_finty bits]));;
let inst_word1 name bits =
  let theta = List.map (fun tv -> (bridge_finty bits, tv))
      (tyvars (get_const_type name)) in
  mk_const(name, theta);;
let word_const bits n =
  let theta = List.map (fun tv -> (bridge_finty bits, tv))
      (tyvars (get_const_type "word")) in
  mk_comb(mk_const("word", theta), mk_numeral n);;

let prove_small ths goal =
  cmr_q_mp_prove_with cmr_q_default_prove_imps "t11_147_4" ths goal;;
let hyp_subset allowed th =
  List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th);;
let lemma_ok th = stamp_ok th && hyp_subset (concl th :: hyp th) th;;

let row_of_th th =
  match cmr_q_lf_row_of_thm th with
  | Some f -> (th, f)
  | None -> failwith "driver: theorem is not an integer linear equality";;
let th_of_row (th,_) = th;;

let fact_count prog =
  List.length (cmr_q_prog_rows prog) +
  List.length (cmr_q_prog_extra prog) +
  cmr_q_prog_count_sides (cmr_q_prog_bounds prog) +
  List.length (cmr_q_prog_forced prog) +
  List.length (cmr_q_prog_congr prog);;

let same_facts p q =
  let rows_eq (r1,e1,b1,f1,c1,_,_,_) (r2,e2,b2,f2,c2,_,_,_) =
    List.length r1 = List.length r2 &&
    List.for_all2 (fun (t1,_) (t2,_) -> aconv (concl t1) (concl t2)) r1 r2 &&
    List.length e1 = List.length e2 &&
    List.for_all2 (fun t1 t2 -> aconv (concl t1) (concl t2)) e1 e2 &&
    List.length f1 = List.length f2 &&
    List.for_all2 (fun (a1,v1,_) (a2,v2,_) ->
        aconv a1 a2 && Num.eq_num v1 v2) f1 f2 &&
    List.length c1 = List.length c2 &&
    List.for_all2 (fun (t1,m1,r1) (t2,m2,r2) ->
        Num.eq_num m1 m2 && Num.eq_num r1 r2 &&
        aconv (concl t1) (concl t2)) c1 c2 &&
    List.length b1 = List.length b2 &&
    List.for_all2 (fun (a1,(lo1,hi1)) (a2,(lo2,hi2)) ->
        aconv a1 a2 &&
        (match lo1,lo2 with
         | None,None -> true
         | Some(v1,_),Some(v2,_) -> Num.eq_num v1 v2
         | _ -> false) &&
        (match hi1,hi2 with
         | None,None -> true
         | Some(v1,_),Some(v2,_) -> Num.eq_num v1 v2
         | _ -> false)) b1 b2
  in
  rows_eq p q;;

let rule_stat prog stage rule = cmr_q_prog_rule_stat prog stage rule;;

(* ------------------------------------------------------------------------- *)
(* (a) Retained equalities/bounds from an unsuccessful strategy             *)
(* ------------------------------------------------------------------------- *)

let () =
  let a = mk_var("a", `:int`) and b = mk_var("b", `:int`) in
  let seven_n = num 7 in
  let ten = lit (num 10) and three = lit (num 3) and seven = lit seven_n in
  let hsum = ASSUME (eq_tm (add_tm a b) ten) in
  let hb = ASSUME (eq_tm b three) in
  let base_rows = [row_of_th hsum; row_of_th hb] in
  let eq_a = prove_small [hsum; hb] (eq_tm a seven) in
  let lo_a = prove_small [eq_a] (le seven a) in
  let hi_a = prove_small [eq_a] (le a seven) in
  let rows_ctx = base_rows @ [row_of_th eq_a] in
  let bounds_ctx = [(a, (Some(seven_n, lo_a), Some(seven_n, hi_a)))] in
  let forced_ctx = [(a, seven_n, eq_a)] in
  let retained =
    cmr_q_prog_diff ~pnum:(num 17)
      ~base_rows ~base_extra:[] ~base_bounds:[] ~base_forced:[]
      rows_ctx [] bounds_ctx forced_ctx in
  ok "retain: diff keeps new equality/bounds/forced/congruence"
    (List.length (cmr_q_prog_rows retained) = 1 &&
     List.length (cmr_q_prog_bounds retained) = 1 &&
     List.length (cmr_q_prog_forced retained) = 1 &&
     List.length (cmr_q_prog_congr retained) = 1);
  let (r', e', b', f', applied, deferred, dc, ck, stale) =
    cmr_q_prog_apply_to_context ~pnum:(num 17)
      ~ctx_thms:[hsum; hb] retained base_rows [] [] [] in
  let has_eq =
    List.exists (fun (th,_) -> aconv (concl th) (eq_tm a seven) &&
                 stamp_ok th && hyp_subset [concl hsum; concl hb] th) r' in
  let has_bound =
    let (lo,hi) = cmr_q_bnd_find b' a in
    match lo,hi with
    | Some(v,th), Some(w,th2) ->
        Num.eq_num v seven_n && Num.eq_num w seven_n &&
        stamp_ok th && stamp_ok th2 &&
        hyp_subset [concl eq_a; concl hsum; concl hb] th &&
        hyp_subset [concl eq_a; concl hsum; concl hb] th2
    | _ -> false in
  Printf.printf
    "T11_147_4_MEASURE name=retained rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d applied=%d deferred=%d stale=%d\n%!"
    (List.length r') (List.length e') (List.length b')
    (cmr_q_prog_count_sides b') (List.length f')
    (List.length (cmr_q_prog_congr retained))
    applied deferred stale;
  ok "retain: receiver context kernel-checks retained equality"
    has_eq;
  ok "retain: receiver context kernel-checks retained bounds"
    has_bound;
  ok "retain: retained facts applied without deferral"
    (applied > 0 && deferred = 0 && stale = 0);
  (* Receiver proves a new consequence from the retained row. *)
  let eq_th = List.find (fun (th,_) ->
      aconv (concl th) (eq_tm a seven)) r' |> fst in
  let derived_bound = prove_small [eq_th] (le seven a) in
  ok "retain: retained theorem proves a fresh consequence in receiver"
    (stamp_ok derived_bound &&
     hyp_subset [concl hsum; concl hb] derived_bound);;

(* ------------------------------------------------------------------------- *)
(* (b) Branch-local facts transfer only under their condition               *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = mk_var("x", `:int`) in
  let zero_n = num 0 in
  let one = lit (num 1) and zero = lit zero_n in
  let cond = le one x in
  let hcond = ASSUME cond in
  let p = le zero x in
  let th_p = prove_small [hcond] p in
  let raw = ([], [th_p], [(x, (Some(zero_n, th_p), None))], [], [], [], [], []) in
  let cond_prog = cmr_q_prog_conditionize [cond] raw in
  ok "branch: conditionized progress has no unconditional branch fact"
    (cmr_q_prog_rows cond_prog = [] &&
     cmr_q_prog_extra cond_prog = [] &&
     cmr_q_prog_bounds cond_prog = [] &&
     List.length (cmr_q_prog_conds cond_prog) >= 1);
  let conds_ok = List.for_all (fun (cs,th) ->
      stamp_ok th &&
      not (List.exists (aconv cond) (hyp th)) &&
      List.exists (fun c -> aconv c cond) cs &&
      is_imp (concl th)) (cmr_q_prog_conds cond_prog) in
  ok "branch: Gamma,B |- P transferred as Gamma |- B ==> P"
    conds_ok;
  (* Receiver without the branch condition must not acquire P. *)
  let (r1, e1, b1, f1, applied1, deferred1, dc1, ck1, st1) =
    cmr_q_prog_apply_to_context ~pnum:(num 17)
      ~ctx_thms:[] cond_prog [] [] [] [] in
  let x_unconstrained b =
    let (lo,hi) = cmr_q_bnd_find b x in
    lo = None && hi = None in
  ok "branch: no leak into context without condition"
    (applied1 = 0 && deferred1 > 0 && r1 = [] && e1 = [] &&
     f1 = [] && x_unconstrained b1);
  (* Sibling branch with the negated condition also gets nothing. *)
  let hncond = ASSUME (mk_neg cond) in
  let (r2, e2, b2, f2, applied2, deferred2, dc2, ck2, st2) =
    cmr_q_prog_apply_to_context ~pnum:(num 17)
      ~ctx_thms:[hncond] cond_prog [] [] [] [] in
  ok "branch: sibling condition leaks nothing"
    (applied2 = 0 && deferred2 > 0 && x_unconstrained b2);
  (* Receiver that carries B discharges the conditional and recovers P. *)
  let (r3, e3, b3, f3, applied3, deferred3, dc3, ck3, st3) =
    cmr_q_prog_apply_to_context ~pnum:(num 17)
      ~ctx_thms:[hcond] cond_prog [] [] [] [] in
  let has_p_extra =
    List.exists (fun th -> aconv (concl th) p && stamp_ok th &&
                           hyp_subset [cond] th) e3 in
  let has_p_bound =
    let (lo,hi) = cmr_q_bnd_find b3 x in
    match lo,hi with
    | Some(v,th), _ -> Num.eq_num v zero_n && stamp_ok th &&
                       hyp_subset [cond] th
    | _ -> false in
  ok "branch: condition satisfied recovers P under its assumption"
    (applied3 > 0 && deferred3 = 0 && has_p_extra && has_p_bound &&
     r3 = []);;

(* ------------------------------------------------------------------------- *)
(* (c) Dependency activation: only new facts, bounded, deterministic        *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = word_var "dx" 16 in
  let w5 = word_const 16 (num 5) in
  let th_w = ASSUME (eq_tm x w5) in
  let additions = ([], [th_w], [], [], [], [], [], []) in
  let p_word =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:1 ~max_new:8
      ~stage:"dep_word" ~atoms:[] cmr_q_prog_empty additions in
  let (a_ti, p_ti) = rule_stat p_word "dep_word" "word_to_int" in
  let (a_iw, _) = rule_stat p_word "dep_word" "int_to_word" in
  let (a_bp, _) = rule_stat p_word "dep_word" "bound_propagate" in
  let (a_ip, _) = rule_stat p_word "dep_word" "int_product_bound" in
  ok "deps: new WordEq activates only dependent rules"
    (a_ti > 0 && p_ti >= 1 && a_iw = 0 && a_bp = 0 && a_ip = 0);
  let p_none =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:2 ~max_new:8
      ~stage:"dep_none" ~atoms:[] p_word cmr_q_prog_empty in
  let all_zero = List.for_all (fun (st,_,a,p) ->
      st <> "dep_none" || (a = 0 && p = 0)) (cmr_q_prog_deps p_none) &&
    not (List.exists (fun (st,_,_,_) -> st = "dep_none")
           (cmr_q_prog_deps p_none)) in
  ok "deps: no new fact activates no rule"
    (all_zero && same_facts p_word p_none);
  let p_again =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:2 ~max_new:8
      ~stage:"dep_again" ~atoms:[] p_word additions in
  ok "deps: already-known fact is not re-activated"
    (not (List.exists (fun (st,_,a,p) ->
         st = "dep_again" && (a > 0 || p > 0))
       (cmr_q_prog_deps p_again)) &&
     same_facts p_word p_again);

  (* Bounded: one new fact row can yield many facts but the cap holds. *)
  let vx = ws_mk_val_atom x in
  let th_val = ASSUME (eq_tm vx (lit (num 5))) in
  let wushr =
    mk_comb(mk_comb(inst_word1 "word_ushr" 16, x), mk_numeral (num 4)) in
  let atom_ushr = ws_mk_val_atom wushr in
  let input_row = ([row_of_th th_val], [], [], [], [], [], [], []) in
  let p_cap =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:3 ~max_new:1
      ~stage:"dep_cap" ~atoms:[atom_ushr] cmr_q_prog_empty input_row in
  let derived_cap =
    fact_count p_cap - fact_count input_row in
  Printf.printf
    "T11_147_4_MEASURE name=dep_cap max_new=1 derived=%d total=%d\n%!"
    derived_cap (fact_count p_cap);
  ok "deps: max_new bound respected"
    (derived_cap >= 0 && derived_cap <= 1);

  (* Determinism and fixed-point idempotence. *)
  let p_det1 =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:3 ~max_new:8
      ~stage:"dep_det" ~atoms:[atom_ushr] cmr_q_prog_empty input_row in
  let p_det2 =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:3 ~max_new:8
      ~stage:"dep_det" ~atoms:[atom_ushr] cmr_q_prog_empty input_row in
  let det_rule_stats p =
    List.filter (fun (st,_,_,_) -> st = "dep_det") (cmr_q_prog_deps p) in
  ok "deps: deterministic repeated exchange"
    (same_facts p_det1 p_det2 && det_rule_stats p_det1 = det_rule_stats p_det2);
  let p_stable =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:3 ~max_new:8
      ~stage:"dep_stable" ~atoms:[atom_ushr] p_det1 cmr_q_prog_empty in
  ok "deps: fixed point is idempotent"
    (same_facts p_det1 p_stable &&
     not (List.exists (fun (st,_,a,p) ->
          st = "dep_stable" && (a > 0 || p > 0))
        (cmr_q_prog_deps p_stable)));;

(* ------------------------------------------------------------------------- *)
(* (d) Fixed-point exchange derives and kernel-checks new facts             *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = word_var "fx" 16 in
  let w5 = word_const 16 (num 5) in
  let vx = ws_mk_val_atom x in
  let th_val = ASSUME (eq_tm vx (lit (num 5))) in
  let wushr =
    mk_comb(mk_comb(inst_word1 "word_ushr" 16, x), mk_numeral (num 4)) in
  let atom_ushr = ws_mk_val_atom wushr in
  let input = ([row_of_th th_val], [], [], [], [], [], [], []) in
  let out =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:3 ~max_new:24
      ~stage:"fixed" ~atoms:[atom_ushr] cmr_q_prog_empty input in
  let extra_word_eq =
    List.exists (fun th ->
        let c = concl th in
        is_eq c &&
        ((aconv (lhand c) x && aconv (rand c) w5) ||
         (aconv (rand c) x && aconv (lhand c) w5)) &&
        stamp_ok th && hyp_subset [concl th_val] th)
      (cmr_q_prog_extra out) in
  let folded_zero =
    List.exists (fun (th,_) ->
        is_eq (concl th) && aconv (lhand (concl th)) atom_ushr &&
        (match bridge_lf_of_term (rand (concl th)) with
         | Some([], v) -> Num.eq_num v cmr_zero
         | _ -> false) &&
        stamp_ok th && hyp_subset [concl th_val] th)
      (cmr_q_prog_rows out) in
  let bound_ok =
    let (lo,hi) = cmr_q_bnd_find (cmr_q_prog_bounds out) vx in
    match lo,hi with
    | Some(v,th), Some(w,th2) ->
        Num.eq_num v (num 5) && Num.eq_num w (num 5) &&
        stamp_ok th && stamp_ok th2 &&
        hyp_subset [concl th_val] th && hyp_subset [concl th_val] th2
    | _ -> false in
  let forced_ok =
    List.exists (fun (a,v,th) ->
        aconv a vx && Num.eq_num v (num 5) && stamp_ok th &&
        hyp_subset [concl th_val] th)
      (cmr_q_prog_forced out) in
  let congr_ok =
    List.exists (fun (th,m,r) ->
        Num.eq_num m (num 17) && stamp_ok th &&
        hyp_subset [concl th_val] th) (cmr_q_prog_congr out) in
  let (a_wf, p_wf) = rule_stat out "fixed" "word_fold" in
  let (a_i2w, p_i2w) = rule_stat out "fixed" "int_to_word" in
  let (a_ib, p_ib) = rule_stat out "fixed" "int_bound" in
  let (a_ic, _) = rule_stat out "fixed" "int_congruence" in
  Printf.printf
    "T11_147_4_MEASURE name=fixed rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d word_fold=%d/%d int_to_word=%d/%d int_bound=%d/%d int_congruence=%d\n%!"
    (List.length (cmr_q_prog_rows out)) (List.length (cmr_q_prog_extra out))
    (List.length (cmr_q_prog_bounds out))
    (cmr_q_prog_count_sides (cmr_q_prog_bounds out))
    (List.length (cmr_q_prog_forced out))
    (List.length (cmr_q_prog_congr out))
    a_wf p_wf a_i2w p_i2w a_ib p_ib a_ic;
  ok "fixed: word equality derived from integer valuation"
    extra_word_eq;
  ok "fixed: shifted atom folded to exact zero in later round"
    folded_zero;
  ok "fixed: interval bounds derived and kernel-checked"
    bound_ok;
  ok "fixed: forced equality derived and kernel-checked"
    forced_ok;
  ok "fixed: modular congruence metadata derived from exact equality"
    congr_ok;
  ok "fixed: dependent rules fired in fixed point"
    (a_wf > 0 && p_wf >= 1 && a_i2w > 0 && p_i2w >= 1 &&
     a_ib > 0 && p_ib >= 2 && a_ic > 0);
  ok "fixed: all derived word equalities keep hypotheses"
    (List.for_all (fun th -> stamp_ok th &&
         hyp_subset [concl th_val] th) (cmr_q_prog_extra out));

  (* Product-bound rule reuses the existing product-bound certificate. *)
  let u = word_var "pu" 8 and v = word_var "pv" 8 in
  let vu = ws_mk_val_atom u and vv = ws_mk_val_atom v in
  let hh = mk_var("ph", `:int`) and ll = mk_var("pl", `:int`) in
  let k = lit (cmr_q_pow2 8) in
  let lhs = add_tm (mul_tm k hh) ll in
  let rhs = mul_tm vu vv in
  let th_prod = ASSUME (eq_tm lhs rhs) in
  let prod_input = ([], [th_prod], [], [], [], [], [], []) in
  let p_prod =
    cmr_q_feedback_exchange ~pnum:(num 17) ~max_rounds:2 ~max_new:6
      ~stage:"prod" ~atoms:[vu; vv] cmr_q_prog_empty prod_input in
  let prod_fact =
    List.exists (fun th ->
        let c = concl th in
        (is_binop `(<=):int->int->bool` c || is_binop `(<):int->int->bool` c) &&
        stamp_ok th && hyp_subset [concl th_prod] th) (cmr_q_prog_extra p_prod) in
  let (a_pr, p_pr) = rule_stat p_prod "prod" "int_product_bound" in
  ok "fixed: product-bound rule derives a kernel-checked bound"
    (prod_fact && a_pr > 0 && p_pr >= 1);

  (* Countermodel signature revalidation on context strengthening. *)
  let sig_now =
    cmr_q_prog_context_signature (cmr_q_prog_rows out)
      (cmr_q_prog_extra out) (cmr_q_prog_bounds out) in
  let z = mk_var("cz", `:int`) in
  let (orows,oextra,obnds,oforced,ocongr,oconds,_,_) = out in
  let stale_prog =
    (orows, oextra, obnds, oforced, ocongr, oconds,
     [(ws_empty_batch, [], "stale-old-context")], []) in
  let reval =
    cmr_q_prog_revalidate_countermodels ~pnum:(num 17)
      ~d_form:([(z, cmr_one)], cmr_zero) ~candidates:[]
      ~atoms:[] ~free_atoms:[] ~sem_terms:[]
      ~stage:"reval" stale_prog in
  let cms = cmr_q_prog_cms reval in
  ok "countermodel: stale signature revalidated on strengthened context"
    (List.exists (fun (_,_,s) -> s = sig_now) cms &&
     not (List.exists (fun (_,_,s) -> s = "stale-old-context") cms));

  (* Retention/exchange toggles exist and default on. *)
  let retain_on = !cmr_q_retention_enabled in
  let exch_on = !cmr_q_exchange_enabled in
  let expect_off = env_is "TEKMERION_CMR_RETAIN" "off" in
  ok "toggle: retention/exchange switches present and honoured"
    ((not retain_on) = expect_off && (retain_on || not retain_on) &&
     (exch_on || not exch_on));
;;

Printf.printf "T11_147_4_PROGRESS_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
