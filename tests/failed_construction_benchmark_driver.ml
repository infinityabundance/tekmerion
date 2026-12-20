(* Permanent failed-construction scaling benchmark driver (T11.126.6).
 *
 * This file is concatenated by tools/failed_construction_benchmark.py after:
 *   - tools/tomont_memory_probe.ml wrapped as module Tek_mem_probe,
 *   - tests/bridge_fwd_cert_shim.ml,
 *   - the verbatim BEGIN/END FWD_CERT_STANDALONE block of
 *     tools/bridge_fwd_mont.ml,
 * and after a small generated configuration prefix (fcb_* constants) that
 * selects the N values, mixed mode, restoration iterations and workload size.
 *
 * It runs in the pinned HOL Light toplevel and exercises:
 *   - genuinely failing bridge certificate constructions through the shipped
 *     fwd_prove_imps dispatcher (bounded failure message, FWD_CERT_NOMATCH),
 *   - real kernel-checked successful constructions (no hypotheses, conclusion
 *     is the stacked implication, axiom stamps in [1;2;3], MP reaches goal),
 *   - mixed successful/failed constructions with retained knowledge (legitimate
 *     growth) and a drop control (abandoned-state control),
 *   - repeated restoration of an immutable/persistent theorem-list snapshot
 *     verified against the HOL kernel constants/axioms/definitions fingerprint
 *     (the closest available transaction/rollback boundary; decision 0017 does
 *     not serialize HOL theorem values).
 *
 * Output is compact per-step FCB_STEP lines plus probe TEK_MEM checkpoints.
 * No synthetic term text is printed; only counts, prefixes and measurements.
 *)

let fcb_wb = Sys.word_size / 8;;

let fcb_now () = Unix.gettimeofday ();;

let fcb_live_bytes () = (Gc.quick_stat ()).Gc.live_words * fcb_wb;;

let fcb_heap_bytes () = (Gc.quick_stat ()).Gc.heap_words * fcb_wb;;

let fcb_top_heap_bytes () = (Gc.quick_stat ()).Gc.top_heap_words * fcb_wb;;

let fcb_alloc_bytes () =
  let minor, promoted, major = Gc.counters () in
  int_of_float ((minor +. major -. promoted) *. float_of_int fcb_wb);;

let fcb_major_collections () = (Gc.quick_stat ()).Gc.major_collections;;

let fcb_rss () =
  let rss, hwm, _, _ = Tek_mem_probe.status_fields () in
  (rss, hwm);;

let fcb_errors = ref 0;;

let fcb_error message =
  incr fcb_errors;
  Printf.printf "FCB_ERROR %s\n%!" message;;

let fcb_starts_with prefix s =
  let n = String.length prefix in
  String.length s >= n && String.sub s 0 n = prefix;;

let fcb_fail_prefix s =
  let n = String.length s in
  let rec stop i =
    if i >= n then i
    else
      match s.[i] with
      | ':' | ' ' | '\t' | '\n' -> i
      | _ -> stop (i + 1)
  in
  let k = stop 0 in
  if k = 0 then "-" else String.sub s 0 k;;

let fcb_kernel_fp () =
  let cs = constants () in
  let ax = axioms () in
  let ds = definitions () in
  let cs_digest =
    Digest.to_hex (Digest.string (String.concat ";" (List.map fst cs)))
  in
  let ds_digest =
    Digest.to_hex
      (Digest.string
         (String.concat ";" (List.map (fun th -> string_of_term (concl th)) ds)))
  in
  (List.length cs, List.length ax, List.length ds, cs_digest, ds_digest);;

let fcb_fp_string (c, a, d, cd, dd) =
  Printf.sprintf "c=%d,a=%d,d=%d,cd=%s,dd=%s" c a d cd dd;;

let fcb_knowledge_digest thms =
  Digest.to_hex
    (Digest.string (String.concat "\n" (List.map (fun th -> string_of_term (concl th)) thms)));;

let rec fcb_tree_nodes tm =
  let acc = 1 in
  if is_comb tm then
    let f, x = dest_comb tm in
    acc + fcb_tree_nodes f + fcb_tree_nodes x
  else if is_abs tm then
    let _, b = dest_abs tm in
    acc + fcb_tree_nodes b
  else acc;;

type fcb_problem = {
  fp_ths : thm list;
  fp_goal : term;
  fp_nodes : int;
};;

let fcb_mk_problem ~tag ~hyps ~success ~vars =
  let n = max 9 hyps in
  let i = Num.num_of_int in
  let lit k = bridge_int_lit (i k) in
  let x = mk_var ("fcb_x_" ^ tag, `:int`) in
  let h0 = ASSUME (BRIDGE_INT_LE x (lit 0)) in
  let extra =
    List.init (n - 1) (fun k ->
        if k < vars - 1 then
          let v = mk_var (Printf.sprintf "fcb_v_%s_%d" tag k, `:int`) in
          ASSUME (BRIDGE_INT_LE (lit 0) v)
        else
          let v = mk_var (Printf.sprintf "fcb_a_%s_%d" tag k, `:int`) in
          let form =
            if k mod 2 = 0 then BRIDGE_INT_LE v x else BRIDGE_INT_LE x v
          in
          ASSUME form)
  in
  let ths = h0 :: extra in
  let goal =
    if success then BRIDGE_INT_LE x (lit 0) else BRIDGE_INT_LE (lit 1) x
  in
  let nodes =
    List.fold_left
      (fun acc th -> acc + fcb_tree_nodes (concl th))
      (fcb_tree_nodes goal) ths
  in
  { fp_ths = ths; fp_goal = goal; fp_nodes = nodes };;

let fcb_check_theorem ths goal th =
  hyp th = [] &&
  aconv (concl th) (bridge_mk_imps ths goal) &&
  List.for_all (fun s -> List.mem s [1; 2; 3]) (stamp_of th) &&
  (let mp = List.fold_left (fun acc h -> MP acc h) th ths in
   aconv (concl mp) goal &&
   List.for_all
     (fun h -> List.exists (aconv h) (List.map concl ths))
     (hyp mp));;

let fcb_attempt_fail ~tag ~hyps ~vars =
  let p = fcb_mk_problem ~tag ~hyps ~success:false ~vars in
  let msg =
    try
      ignore (fwd_prove_imps "fcb_fail" p.fp_ths p.fp_goal);
      ""
    with
    | Failure s -> s
    | exn -> "EXN:" ^ Printexc.to_string exn
  in
  (msg, p.fp_nodes);;

let fcb_attempt_success ~tag ~hyps ~vars =
  let p = fcb_mk_problem ~tag ~hyps ~success:true ~vars in
  try
    let th = fwd_prove_imps "fcb_ok" p.fp_ths p.fp_goal in
    let ok = fcb_check_theorem p.fp_ths p.fp_goal th in
    (Some th, p.fp_nodes, ok, "")
  with
  | Failure s -> (None, p.fp_nodes, false, s)
  | exn -> (None, p.fp_nodes, false, "EXN:" ^ Printexc.to_string exn);;

let fcb_sum_tree_nodes thms =
  List.fold_left (fun acc th -> acc + fcb_tree_nodes (concl th)) 0 thms;;

let fcb_probe_roots thms max_roots =
  let rec take k acc = function
    | [] -> List.rev acc
    | th :: rest ->
        if k <= 0 then List.rev acc
        else take (k - 1) (concl th :: acc) rest
  in
  take max_roots [] thms;;

type fcb_snapshot = {
  sn_thms : thm list;
  sn_count : int;
  sn_nodes : int;
  sn_digest : string;
  sn_fp : int * int * int * string * string;
};;

let fcb_take_snapshot knowledge =
  let thms = !knowledge in
  {
    sn_thms = thms;
    sn_count = List.length thms;
    sn_nodes = fcb_sum_tree_nodes thms;
    sn_digest = fcb_knowledge_digest thms;
    sn_fp = fcb_kernel_fp ();
  };;

let fcb_restore_snapshot knowledge sn =
  knowledge := sn.sn_thms;
  List.length !knowledge = sn.sn_count &&
  fcb_knowledge_digest !knowledge = sn.sn_digest &&
  fcb_kernel_fp () = sn.sn_fp;;

let fcb_sample_goal ~tag ~hyps ~vars ~success =
  (fcb_mk_problem ~tag ~hyps ~success ~vars).fp_goal;;

let fcb_emit_case_begin ~case ~kind ~n ~workload =
  let live = fcb_live_bytes () in
  let heap = fcb_heap_bytes () in
  let top = fcb_top_heap_bytes () in
  let rss, hwm = fcb_rss () in
  let alloc = fcb_alloc_bytes () in
  Printf.printf
    "FCB_CASE_BEGIN case=%s kind=%s n=%d workload=%s baseline_live_bytes=%d \
     baseline_heap_bytes=%d baseline_top_heap_bytes=%d baseline_rss_kb=%d \
     baseline_hwm_kb=%d baseline_alloc_bytes=%d\n%!"
    case kind n workload live heap top rss hwm alloc;;

let fcb_emit_case_end ~case ~kind ~n ~steps ~fail_count ~success_count
    ~restore_count ~fail_bad ~success_bad ~retained_thms ~retained_tree_nodes
    ~end_live ~end_heap ~end_top ~end_rss ~end_hwm ~end_alloc ~case_alloc
    ~elapsed ~reclaim_count ~snapshot_verified =
  Printf.printf
    "FCB_CASE_END case=%s kind=%s n=%d steps=%d fail_count=%d \
     success_count=%d restore_count=%d fail_class_bad=%d success_bad=%d \
     retained_thms=%d retained_tree_nodes=%d end_live_bytes=%d \
     end_heap_bytes=%d end_top_heap_bytes=%d end_rss_kb=%d end_hwm_kb=%d \
     end_alloc_bytes=%d case_alloc_bytes=%d elapsed_s=%.6f reclaim_count=%d \
     snapshot_verified=%d\n%!"
    case kind n steps fail_count success_count restore_count fail_bad
    success_bad retained_thms retained_tree_nodes end_live end_heap end_top
    end_rss end_hwm end_alloc case_alloc elapsed reclaim_count
    snapshot_verified;;

let fcb_emit_step ~case ~kind ~n ~step ~feature ~baseline_live ~post_live
    ~post_full_live ~peak_live ~post_rss ~post_hwm ~heap ~top ~alloc
    ~step_alloc ~elapsed ~fail_msg_len ~fail_prefix ~success_checked ~verified
    ~retained ~reclaimed ~knowledge_thms ~knowledge_nodes ~construction_nodes
    ~full_gc ~major =
  Printf.printf
    "FCB_STEP case=%s kind=%s n=%d step=%d feature=%s \
     baseline_live_bytes=%d post_live_bytes=%d post_full_live_bytes=%d \
     peak_live_bytes=%d post_rss_kb=%d post_hwm_kb=%d heap_bytes=%d \
     top_heap_bytes=%d alloc_bytes=%d step_alloc_bytes=%d elapsed_s=%.6f \
     fail_msg_len=%d fail_prefix=%s success_checked=%d verified=%d \
     retained=%d reclaimed=%d knowledge_thms=%d knowledge_nodes=%d \
     construction_nodes=%d full_gc=%d major_collections=%d\n%!"
    case kind n step feature baseline_live post_live post_full_live peak_live
    post_rss post_hwm heap top alloc step_alloc elapsed fail_msg_len fail_prefix
    success_checked verified retained reclaimed knowledge_thms knowledge_nodes
    construction_nodes full_gc major;;

let fcb_failed_prefix_ok msg =
  msg <> "" &&
  String.length msg <= 1024 &&
  (fcb_starts_with "FWD_" msg || fcb_starts_with "BRIDGE_FWD_" msg);;

let fcb_full_gc_due ~n ~step =
  n <= 10 || step = n || step mod max 1 (n / 10) = 0;;

let fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm
    ~heap ~top ~alloc ~do_full_gc =
  let post_full_live =
    if do_full_gc then begin
      Gc.full_major ();
      fcb_live_bytes ()
    end else -1
  in
  let peak_live =
    max baseline_live
      (max post_live (if post_full_live >= 0 then post_full_live else baseline_live))
  in
  (post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc);;

let fcb_run_failure_case n =
  let case = Printf.sprintf "fail_%d" n in
  let workload =
    Printf.sprintf "hyps=%d;vars=%d" fcb_fail_hyps fcb_vars
  in
  Gc.full_major ();
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":begin")
    [ fcb_sample_goal ~tag:"begin" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ];
  Gc.full_major ();
  let case_alloc0 = fcb_alloc_bytes () in
  let case_t0 = fcb_now () in
  let reclaim0 = !fwd_reclaim_count in
  fcb_emit_case_begin ~case ~kind:"fail" ~n ~workload;
  let steps = ref 0 in
  let fail_count = ref 0 in
  let fail_bad = ref 0 in
  for i = 1 to n do
    let tag = Printf.sprintf "f%d_%d" n i in
    let baseline_live = fcb_live_bytes () in
    let case_alloc_before = fcb_alloc_bytes () in
    let t0 = fcb_now () in
    let msg, nodes = fcb_attempt_fail ~tag ~hyps:fcb_fail_hyps ~vars:fcb_vars in
    let elapsed = fcb_now () -. t0 in
    let post_live = fcb_live_bytes () in
    let post_rss, post_hwm = fcb_rss () in
    let heap = fcb_heap_bytes () in
    let top = fcb_top_heap_bytes () in
    let alloc = fcb_alloc_bytes () in
    let do_full = fcb_full_gc_due ~n ~step:i in
    let post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc =
      fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm ~heap ~top
        ~alloc ~do_full_gc:do_full
    in
    let msg_len = String.length msg in
    let prefix = if msg = "" then "NOFAIL" else fcb_fail_prefix msg in
    let ok = fcb_failed_prefix_ok msg in
    if not ok then begin
      incr fail_bad;
      fcb_error (Printf.sprintf "failure case=%s step=%d bad_prefix=%s len=%d"
                   case i prefix msg_len)
    end;
    incr steps;
    incr fail_count;
    fcb_emit_step ~case ~kind:"fail" ~n ~step:i ~feature:"failed_construction"
      ~baseline_live ~post_live ~post_full_live ~peak_live ~post_rss ~post_hwm
      ~heap ~top ~alloc ~step_alloc:(alloc - case_alloc_before) ~elapsed
      ~fail_msg_len:msg_len ~fail_prefix:prefix ~success_checked:0 ~verified:0
      ~retained:0 ~reclaimed:(!fwd_reclaim_count - reclaim0) ~knowledge_thms:0
      ~knowledge_nodes:0 ~construction_nodes:nodes
      ~full_gc:(if do_full then 1 else 0) ~major:(fcb_major_collections ())
  done;
  Gc.full_major ();
  let end_live = fcb_live_bytes () in
  let end_heap = fcb_heap_bytes () in
  let end_top = fcb_top_heap_bytes () in
  let end_rss, end_hwm = fcb_rss () in
  let end_alloc = fcb_alloc_bytes () in
  let elapsed = fcb_now () -. case_t0 in
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":end")
    [ fcb_sample_goal ~tag:"end" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ];
  fcb_emit_case_end ~case ~kind:"fail" ~n ~steps:!steps
    ~fail_count:!fail_count ~success_count:0 ~restore_count:0
    ~fail_bad:!fail_bad ~success_bad:0 ~retained_thms:0 ~retained_tree_nodes:0
    ~end_live ~end_heap ~end_top ~end_rss ~end_hwm ~end_alloc
    ~case_alloc:(end_alloc - case_alloc0)
    ~elapsed ~reclaim_count:(!fwd_reclaim_count - reclaim0)
    ~snapshot_verified:0;;

let fcb_run_mixed_case ~n ~retain =
  let case =
    Printf.sprintf "mixed_%s_%d" (if retain then "retain" else "drop") n
  in
  let workload =
    Printf.sprintf "hyps=%d/%d;vars=%d;retain=%d" fcb_fail_hyps
      fcb_success_hyps fcb_vars (if retain then 1 else 0)
  in
  let knowledge = ref [] in
  let knowledge_nodes = ref 0 in
  Gc.full_major ();
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":begin")
    (fcb_probe_roots !knowledge 64 @
     [ fcb_sample_goal ~tag:"begin" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ]);
  Gc.full_major ();
  let case_alloc0 = fcb_alloc_bytes () in
  let case_t0 = fcb_now () in
  let reclaim0 = !fwd_reclaim_count in
  fcb_emit_case_begin ~case ~kind:(if retain then "mixed_retain" else "mixed_drop")
    ~n ~workload;
  let steps = ref 0 in
  let fail_count = ref 0 in
  let success_count = ref 0 in
  let fail_bad = ref 0 in
  let success_bad = ref 0 in
  for i = 1 to n do
    let is_success = i mod 2 = 0 in
    let baseline_live = fcb_live_bytes () in
    let case_alloc_before = fcb_alloc_bytes () in
    let t0 = fcb_now () in
    if is_success then begin
      let tag = Printf.sprintf "m%d_s%d" n i in
      let opt_th, nodes, ok, msg =
        fcb_attempt_success ~tag ~hyps:fcb_success_hyps ~vars:fcb_vars
      in
      let elapsed = fcb_now () -. t0 in
      let post_live = fcb_live_bytes () in
      let post_rss, post_hwm = fcb_rss () in
      let heap = fcb_heap_bytes () in
      let top = fcb_top_heap_bytes () in
      let alloc = fcb_alloc_bytes () in
      let do_full = fcb_full_gc_due ~n ~step:i in
      let post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc =
        fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm ~heap
          ~top ~alloc ~do_full_gc:do_full
      in
      (match opt_th with
      | Some th when ok ->
          if retain then begin
            knowledge := th :: !knowledge;
            knowledge_nodes := !knowledge_nodes + fcb_tree_nodes (concl th)
          end
      | Some _ ->
          incr success_bad;
          fcb_error (Printf.sprintf "mixed case=%s step=%d kernel_check_failed" case i)
      | None ->
          incr success_bad;
          fcb_error (Printf.sprintf "mixed case=%s step=%d success_raised=%s"
                       case i (fcb_fail_prefix msg)));
      incr steps;
      incr success_count;
      fcb_emit_step ~case ~kind:"mixed" ~n ~step:i ~feature:"success"
        ~baseline_live ~post_live ~post_full_live ~peak_live ~post_rss ~post_hwm
        ~heap ~top ~alloc ~step_alloc:(alloc - case_alloc_before) ~elapsed
        ~fail_msg_len:(String.length msg)
        ~fail_prefix:(if msg = "" then "-" else fcb_fail_prefix msg)
        ~success_checked:(if ok then 1 else 0) ~verified:0
        ~retained:(if retain && ok then 1 else 0) ~reclaimed:0
        ~knowledge_thms:(List.length !knowledge)
        ~knowledge_nodes:!knowledge_nodes ~construction_nodes:nodes
        ~full_gc:(if do_full then 1 else 0) ~major:(fcb_major_collections ())
    end else begin
      let tag = Printf.sprintf "m%d_f%d" n i in
      let msg, nodes = fcb_attempt_fail ~tag ~hyps:fcb_fail_hyps ~vars:fcb_vars in
      let elapsed = fcb_now () -. t0 in
      let post_live = fcb_live_bytes () in
      let post_rss, post_hwm = fcb_rss () in
      let heap = fcb_heap_bytes () in
      let top = fcb_top_heap_bytes () in
      let alloc = fcb_alloc_bytes () in
      let do_full = fcb_full_gc_due ~n ~step:i in
      let post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc =
        fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm ~heap
          ~top ~alloc ~do_full_gc:do_full
      in
      let msg_len = String.length msg in
      let prefix = if msg = "" then "NOFAIL" else fcb_fail_prefix msg in
      let ok = fcb_failed_prefix_ok msg in
      if not ok then begin
        incr fail_bad;
        fcb_error (Printf.sprintf "mixed fail case=%s step=%d prefix=%s" case i prefix)
      end;
      incr steps;
      incr fail_count;
      fcb_emit_step ~case ~kind:"mixed" ~n ~step:i ~feature:"failed_construction"
        ~baseline_live ~post_live ~post_full_live ~peak_live ~post_rss ~post_hwm
        ~heap ~top ~alloc ~step_alloc:(alloc - case_alloc_before) ~elapsed
        ~fail_msg_len:msg_len ~fail_prefix:prefix ~success_checked:0 ~verified:0
        ~retained:0 ~reclaimed:(!fwd_reclaim_count - reclaim0)
        ~knowledge_thms:(List.length !knowledge)
        ~knowledge_nodes:!knowledge_nodes ~construction_nodes:nodes
        ~full_gc:(if do_full then 1 else 0) ~major:(fcb_major_collections ())
    end
  done;
  Gc.full_major ();
  let end_live = fcb_live_bytes () in
  let end_heap = fcb_heap_bytes () in
  let end_top = fcb_top_heap_bytes () in
  let end_rss, end_hwm = fcb_rss () in
  let end_alloc = fcb_alloc_bytes () in
  let elapsed = fcb_now () -. case_t0 in
  let retained_thms = List.length !knowledge in
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":end")
    (fcb_probe_roots !knowledge 64 @
     [ fcb_sample_goal ~tag:"end" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ]);
  fcb_emit_case_end ~case
    ~kind:(if retain then "mixed_retain" else "mixed_drop") ~n ~steps:!steps
    ~fail_count:!fail_count ~success_count:!success_count ~restore_count:0
    ~fail_bad:!fail_bad ~success_bad:!success_bad ~retained_thms
    ~retained_tree_nodes:!knowledge_nodes ~end_live
    ~end_heap ~end_top ~end_rss ~end_hwm ~end_alloc
    ~case_alloc:(end_alloc - case_alloc0) ~elapsed
    ~reclaim_count:(!fwd_reclaim_count - reclaim0) ~snapshot_verified:0;;

let fcb_run_restore_case () =
  let iterations = fcb_restore_iterations in
  let fail_per_cycle = max 0 fcb_restore_fail_per_cycle in
  let success_per_cycle = max 0 fcb_restore_success_per_cycle in
  let case = Printf.sprintf "restore_%d" iterations in
  let workload =
    Printf.sprintf "seed=%d;fail=%d;success=%d;full_gc=%d" fcb_restore_seed_successes
      fail_per_cycle success_per_cycle (if fcb_restore_full_gc then 1 else 0)
  in
  let knowledge = ref [] in
  let knowledge_nodes = ref 0 in
  let success_bad = ref 0 in
  let fail_bad = ref 0 in
  for s = 1 to fcb_restore_seed_successes do
    let tag = Printf.sprintf "seed_%d" s in
    let opt_th, _, ok, msg =
      fcb_attempt_success ~tag ~hyps:fcb_success_hyps ~vars:fcb_vars
    in
    match opt_th with
    | Some th when ok ->
        knowledge := th :: !knowledge;
        knowledge_nodes := !knowledge_nodes + fcb_tree_nodes (concl th)
    | _ ->
        incr success_bad;
        fcb_error (Printf.sprintf "restore seed failed prefix=%s"
                     (if msg = "" then "NOFAIL" else fcb_fail_prefix msg))
  done;
  Gc.full_major ();
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":begin")
    (fcb_probe_roots !knowledge 64 @
     [ fcb_sample_goal ~tag:"begin" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ]);
  Gc.full_major ();
  let case_alloc0 = fcb_alloc_bytes () in
  let case_t0 = fcb_now () in
  let reclaim0 = !fwd_reclaim_count in
  fcb_emit_case_begin ~case ~kind:"restore" ~n:iterations ~workload;
  let snapshot = fcb_take_snapshot knowledge in
  let seed_count = List.length !knowledge in
  let steps = ref 0 in
  let fail_count = ref 0 in
  let success_count = ref 0 in
  let restore_count = ref 0 in
  let restore_verified_count = ref 0 in
  for cycle = 1 to iterations do
    for j = 1 to fail_per_cycle do
      let baseline_live = fcb_live_bytes () in
      let case_alloc_before = fcb_alloc_bytes () in
      let t0 = fcb_now () in
      let tag = Printf.sprintf "r%d_f%d" cycle j in
      let msg, nodes = fcb_attempt_fail ~tag ~hyps:fcb_fail_hyps ~vars:fcb_vars in
      let elapsed = fcb_now () -. t0 in
      let post_live = fcb_live_bytes () in
      let post_rss, post_hwm = fcb_rss () in
      let heap = fcb_heap_bytes () in
      let top = fcb_top_heap_bytes () in
      let alloc = fcb_alloc_bytes () in
      let do_full = fcb_full_gc_due ~n:iterations ~step:cycle in
      let post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc =
        fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm ~heap
          ~top ~alloc ~do_full_gc:do_full
      in
      let msg_len = String.length msg in
      let prefix = if msg = "" then "NOFAIL" else fcb_fail_prefix msg in
      let ok = fcb_failed_prefix_ok msg in
      if not ok then begin
        incr fail_bad;
        fcb_error (Printf.sprintf "restore fail case=%s cycle=%d prefix=%s" case cycle prefix)
      end;
      if List.length !knowledge <> seed_count then begin
        incr fail_bad;
        fcb_error (Printf.sprintf "restore knowledge changed by failure cycle=%d" cycle)
      end;
      incr steps;
      incr fail_count;
      fcb_emit_step ~case ~kind:"restore" ~n:iterations ~step:cycle
        ~feature:"failed_construction" ~baseline_live ~post_live
        ~post_full_live ~peak_live ~post_rss ~post_hwm ~heap ~top ~alloc
        ~step_alloc:(alloc - case_alloc_before) ~elapsed ~fail_msg_len:msg_len
        ~fail_prefix:prefix ~success_checked:0 ~verified:0 ~retained:0
        ~reclaimed:(!fwd_reclaim_count - reclaim0)
        ~knowledge_thms:(List.length !knowledge)
        ~knowledge_nodes:!knowledge_nodes ~construction_nodes:nodes
        ~full_gc:(if do_full then 1 else 0) ~major:(fcb_major_collections ())
    done;
    for j = 1 to success_per_cycle do
      let baseline_live = fcb_live_bytes () in
      let case_alloc_before = fcb_alloc_bytes () in
      let t0 = fcb_now () in
      let tag = Printf.sprintf "r%d_s%d" cycle j in
      let opt_th, nodes, ok, msg =
        fcb_attempt_success ~tag ~hyps:fcb_success_hyps ~vars:fcb_vars
      in
      let elapsed = fcb_now () -. t0 in
      let post_live = fcb_live_bytes () in
      let post_rss, post_hwm = fcb_rss () in
      let heap = fcb_heap_bytes () in
      let top = fcb_top_heap_bytes () in
      let alloc = fcb_alloc_bytes () in
      let do_full = fcb_full_gc_due ~n:iterations ~step:cycle in
      let post_live, post_full_live, peak_live, post_rss, post_hwm, heap, top, alloc =
        fcb_step_metrics ~baseline_live ~post_live ~post_rss ~post_hwm ~heap
          ~top ~alloc ~do_full_gc:do_full
      in
      (match opt_th with
      | Some th when ok ->
          knowledge := th :: !knowledge;
          knowledge_nodes := !knowledge_nodes + fcb_tree_nodes (concl th)
      | Some _ ->
          incr success_bad;
          fcb_error (Printf.sprintf "restore success check failed cycle=%d" cycle)
      | None ->
          incr success_bad;
          fcb_error (Printf.sprintf "restore success raised cycle=%d prefix=%s"
                       cycle (if msg = "" then "NOFAIL" else fcb_fail_prefix msg)));
      incr steps;
      incr success_count;
      fcb_emit_step ~case ~kind:"restore" ~n:iterations ~step:cycle
        ~feature:"success" ~baseline_live ~post_live ~post_full_live
        ~peak_live ~post_rss ~post_hwm ~heap ~top ~alloc
        ~step_alloc:(alloc - case_alloc_before) ~elapsed
        ~fail_msg_len:(String.length msg)
        ~fail_prefix:(if msg = "" then "-" else fcb_fail_prefix msg)
        ~success_checked:(if ok then 1 else 0) ~verified:0 ~retained:1
        ~reclaimed:0 ~knowledge_thms:(List.length !knowledge)
        ~knowledge_nodes:!knowledge_nodes ~construction_nodes:nodes
        ~full_gc:(if do_full then 1 else 0) ~major:(fcb_major_collections ())
    done;
    let baseline_live = fcb_live_bytes () in
    let case_alloc_before = fcb_alloc_bytes () in
    let t0 = fcb_now () in
    let ok = fcb_restore_snapshot knowledge snapshot in
    knowledge_nodes := snapshot.sn_nodes;
    let restored_live = fcb_live_bytes () in
    if fcb_restore_full_gc then Gc.full_major ();
    let elapsed = fcb_now () -. t0 in
    let post_live = fcb_live_bytes () in
    let post_full_live = if fcb_restore_full_gc then post_live else -1 in
    let peak_live = max baseline_live (max restored_live post_live) in
    let post_rss, post_hwm = fcb_rss () in
    let heap = fcb_heap_bytes () in
    let top = fcb_top_heap_bytes () in
    let alloc = fcb_alloc_bytes () in
    let verified_now =
      ok &&
      List.length !knowledge = snapshot.sn_count &&
      fcb_knowledge_digest !knowledge = snapshot.sn_digest &&
      fcb_kernel_fp () = snapshot.sn_fp
    in
    if verified_now then incr restore_verified_count
    else begin
      incr fail_bad;
      fcb_error (Printf.sprintf "restore verification failed cycle=%d" cycle)
    end;
    incr steps;
    incr restore_count;
    fcb_emit_step ~case ~kind:"restore" ~n:iterations ~step:cycle
      ~feature:"snapshot_restore" ~baseline_live ~post_live ~post_full_live
      ~peak_live ~post_rss ~post_hwm ~heap ~top ~alloc
      ~step_alloc:(alloc - case_alloc_before) ~elapsed ~fail_msg_len:0
      ~fail_prefix:"-" ~success_checked:0 ~verified:(if verified_now then 1 else 0)
      ~retained:0 ~reclaimed:(!fwd_reclaim_count - reclaim0)
      ~knowledge_thms:(List.length !knowledge)
      ~knowledge_nodes:!knowledge_nodes ~construction_nodes:0
      ~full_gc:(if fcb_restore_full_gc then 1 else 0)
      ~major:(fcb_major_collections ())
  done;
  (* A success in the last cycle is dropped by the restore; verify again. *)
  let final_ok = fcb_restore_snapshot knowledge snapshot in
  Gc.full_major ();
  let end_live = fcb_live_bytes () in
  let end_heap = fcb_heap_bytes () in
  let end_top = fcb_top_heap_bytes () in
  let end_rss, end_hwm = fcb_rss () in
  let end_alloc = fcb_alloc_bytes () in
  let elapsed = fcb_now () -. case_t0 in
  let snapshot_verified =
    final_ok &&
    List.length !knowledge = snapshot.sn_count &&
    fcb_knowledge_digest !knowledge = snapshot.sn_digest &&
    fcb_kernel_fp () = snapshot.sn_fp
  in
  if not snapshot_verified then begin
    incr fail_bad;
    fcb_error (Printf.sprintf "restore final snapshot verification failed case=%s" case)
  end;
  Tek_mem_probe.stage_terms ("fcb:" ^ case ^ ":end")
    (fcb_probe_roots !knowledge 64 @
     [ fcb_sample_goal ~tag:"end" ~hyps:fcb_fail_hyps ~vars:fcb_vars ~success:false ]);
  fcb_emit_case_end ~case ~kind:"restore" ~n:iterations ~steps:!steps
    ~fail_count:!fail_count ~success_count:!success_count
    ~restore_count:!restore_count ~fail_bad:!fail_bad ~success_bad:!success_bad
    ~retained_thms:seed_count ~retained_tree_nodes:!knowledge_nodes
    ~end_live ~end_heap ~end_top ~end_rss ~end_hwm
    ~end_alloc ~case_alloc:(end_alloc - case_alloc0) ~elapsed
    ~reclaim_count:(!fwd_reclaim_count - reclaim0)
    ~snapshot_verified:(if snapshot_verified then 1 else 0);
  Printf.printf "FCB_RESTORE_VERIFIED case=%s verified=%d total=%d\n%!" case
    !restore_verified_count !restore_count;;

let () =
  let fp = fcb_kernel_fp () in
  Printf.printf
    "FCB_BEGIN schema=%d kernel_constants=%d kernel_axioms=%d \
     kernel_definitions=%d kernel_fp=%s n_list=%s mixed_n_list=%s \
     restore_iterations=%d fail_hyps=%d success_hyps=%d vars=%d\n%!"
    fcb_schema (let c,_,_,_,_ = fp in c) (let _,a,_,_,_ = fp in a)
    (let _,_,d,_,_ = fp in d) (fcb_fp_string fp)
    (String.concat "," (List.map string_of_int fcb_n_list))
    (String.concat "," (List.map string_of_int fcb_mixed_n_list))
    fcb_restore_iterations fcb_fail_hyps fcb_success_hyps fcb_vars;
  List.iter (fun n -> if n > 0 then fcb_run_failure_case n) fcb_n_list;
  List.iter
    (fun n ->
      if n > 0 then begin
        fcb_run_mixed_case ~n ~retain:true;
        if fcb_mixed_include_drop then fcb_run_mixed_case ~n ~retain:false
      end)
    fcb_mixed_n_list;
  if fcb_restore_iterations > 0 then fcb_run_restore_case ();
  let fp_end = fcb_kernel_fp () in
  Printf.printf
    "FCB_DONE errors=%d kernel_fp_unchanged=%d kernel_fp=%s\n%!" !fcb_errors
    (if fp_end = fp then 1 else 0)
    (fcb_fp_string fp_end);
  exit (if !fcb_errors = 0 && fp_end = fp then 0 else 2);;
