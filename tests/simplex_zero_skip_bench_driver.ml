(* Benchmark driver for tests/simplex_zero_skip_bench.sh (T11.141.1).
 *
 * Measures the shipped zero-skipping exact simplex against the embedded dense
 * reference implementation of the original algorithm on deterministic systems
 * whose dimensions match recorded CMUL Phase-I simplex statistics:
 *   - P384 alt recorded averages: rows 15523/947 = 16.4, cols 26878/947 = 28.4,
 *     iterations 19376/947 = 20.5  (t11_138_p384alt_word_congruence_measurements)
 *   - P521 alt recorded averages: rows 56655/3067 = 18.5, cols 61477/3067 = 20.0,
 *     iterations 57976/3067 = 18.9  (same measurements directory)
 *   - P384 full recorded averages: rows 271017/4162 = 65.1,
 *     cols 700074/4162 = 168.2, iterations 785760/4162 = 188.8
 *     (t11_138_branch_cost_measurements/fwd_stats_final.txt)
 *
 * Reports CPU time (Sys.time), Gc.quick_stat minor/major/promoted words,
 * Gc.allocated_bytes, pivot counts, dense vs zero-skip update slots,
 * zero-entry skips, nonzero multiplications and speedup.  Includes honest
 * negative controls with dense/full pivot rows and an iteration-limited
 * control exercised through the same budget refusal branch. *)

type meas = {
  cpu : float;
  minor_words : float;
  major_words : float;
  promoted_words : float;
  alloc_bytes : float;
};;

let measure_once f =
  Gc.full_major ();
  let q0 = Gc.quick_stat () in
  let a0 = Gc.allocated_bytes () in
  let t0 = Sys.time () in
  let r = f () in
  let t1 = Sys.time () in
  let a1 = Gc.allocated_bytes () in
  let q1 = Gc.quick_stat () in
  ({ cpu = t1 -. t0;
     minor_words = q1.minor_words -. q0.minor_words;
     major_words = q1.major_words -. q0.major_words;
     promoted_words = q1.promoted_words -. q0.promoted_words;
     alloc_bytes = a1 -. a0 }, r);;

type bench_case = {
  bname : string;
  bkind : string;
  blabel : string;
  matrix : Num.num array array;
  rhs : Num.num array;
  ncols : int;
  reps : int;
};;

(* Cert-like system: m_atoms atom rows + one constant row; 2*n_eq +/- pairs,
   n_ineq inequality columns and one negated-goal column; rhs = (0..0,-1). *)
let gen_cert_like m_atoms n_eq n_ineq support maxv seed =
  let ncols = 2 * n_eq + n_ineq + 1 in
  let m = m_atoms + 1 in
  let total_col = 2 * n_eq + n_ineq in
  let r = rng_make seed in
  let a = Array.init m (fun _ -> Array.make ncols 0) in
  let fill_col j const_mode =
    let chosen = ref [] in
    let attempts = ref 0 in
    while List.length !chosen < support && !attempts < 8 * support do
      incr attempts;
      let row_i = rng_range r 0 (m_atoms - 1) in
      if not (List.mem row_i !chosen) then chosen := row_i :: !chosen
    done;
    List.iter (fun row_i ->
        let v = rng_range r (-maxv) maxv in
        a.(row_i).(j) <- (if v = 0 then 1 else v)) !chosen;
    a.(m_atoms).(j) <-
      (if const_mode = 0 then 0
       else if const_mode = 1 then rng_range r (-maxv) maxv
       else -1)
  in
  for k = 0 to n_eq - 1 do
    fill_col k 0;
    for row_i = 0 to m_atoms do
      a.(row_i).(n_eq + k) <- - a.(row_i).(k)
    done
  done;
  for j = 0 to n_ineq - 1 do fill_col (2 * n_eq + j) 1 done;
  fill_col total_col 2;
  let rhs = Array.make m 0 in
  rhs.(m_atoms) <- -1;
  mat_of_int_arrays a, nums_of_int_array rhs, ncols;;

let gen_dense_feasible m ncols seed =
  let rows = Array.init m (fun r ->
      Array.init ncols (fun j ->
          1 + ((r * 13 + j * 7 + seed) mod 11))) in
  let rhs = Array.init m (fun r ->
      let s = ref 0 in
      for j = 0 to ncols - 1 do s := !s + rows.(r).(j) done;
      !s) in
  mat_of_int_arrays rows, nums_of_int_array rhs, ncols;;

let make_cases () =
  let feas16_rows, feas16_rhs, _ = gen_feasible_sparse 16 28 3 3 111 in
  let feas18_rows, feas18_rhs, _ = gen_feasible_sparse 18 20 3 3 122 in
  let full_sparse_rows, full_sparse_rhs, _ = gen_feasible_sparse 65 168 3 3 133 in
  let cert65_m, cert65_rhs, cert65_n = gen_cert_like 64 40 87 4 4 31 in
  let dense2_m, dense2_rhs, dense2_n = gen_dense_feasible 2 50 4 in
  let dense1_m, dense1_rhs, dense1_n = gen_dense_feasible 1 200 0 in
  [
    { bname = "p384_alt_dim_16x28_feasible";
      bkind = "feasible";
      blabel = "recorded P384-alt dims (avg 16.4x28.4)";
      matrix = mat_of_int_arrays feas16_rows;
      rhs = nums_of_int_array feas16_rhs;
      ncols = 28; reps = 50 };
    { bname = "p521_alt_dim_18x20_feasible";
      bkind = "feasible";
      blabel = "recorded P521-alt dims (avg 18.5x20.0)";
      matrix = mat_of_int_arrays feas18_rows;
      rhs = nums_of_int_array feas18_rhs;
      ncols = 20; reps = 50 };
    { bname = "p384_full_dim_65x168_cert_sparse";
      bkind = "feasible";
      blabel = "recorded P384-full dims (avg 65.1x168.2), cert layout";
      matrix = cert65_m;
      rhs = cert65_rhs;
      ncols = cert65_n; reps = 10 };
    { bname = "p384_full_dim_65x168_feasible_sparse";
      bkind = "feasible";
      blabel = "recorded P384-full dims (avg 65.1x168.2), sparse fill-in";
      matrix = mat_of_int_arrays full_sparse_rows;
      rhs = nums_of_int_array full_sparse_rhs;
      ncols = 168;
      reps = 2 };
    { bname = "negative_control_dense_2x50";
      bkind = "dense-negative-control";
      blabel = "dense rows, near-full pivot rows (density ~0.95)";
      matrix = dense2_m;
      rhs = dense2_rhs;
      ncols = dense2_n; reps = 2000 };
    { bname = "negative_control_full_1x200";
      bkind = "dense-negative-control";
      blabel = "single full pivot row (density 1.0, zero skips)";
      matrix = dense1_m;
      rhs = dense1_rhs;
      ncols = dense1_n; reps = 5000 };
  ];;

let () =
  let cases = make_cases () in
  let n_done = ref 0 in
  List.iter (fun c ->
      incr n_done;
      let rows = Array.length c.matrix in
      let dense_out_ref = ref None in
      let skip_out_ref = ref None in
      let dense_times = ref [] and skip_times = ref [] in
      let dense_reps = ref [] and skip_reps = ref [] in
      for rep = 1 to c.reps do
        let dm, dres = measure_once (fun () ->
            run_prod dense_lp_feasible c.matrix c.rhs c.ncols) in
        dense_reps := dm :: !dense_reps;
        dense_times := dm.cpu :: !dense_times;
        (if rep = 1 then dense_out_ref := Some dres
         else
           (match !dense_out_ref with
            | Some a ->
                if not (same_outcome a dres) then
                  check (c.bname ^ ": dense deterministic outcome") false
            | None -> ()));
        let sm, sres = measure_once (fun () ->
            run_prod cmr_cert_lp_feasible c.matrix c.rhs c.ncols) in
        skip_reps := sm :: !skip_reps;
        skip_times := sm.cpu :: !skip_times;
        (if rep = 1 then skip_out_ref := Some sres
         else
           (match !skip_out_ref with
            | Some a ->
                if not (same_outcome a sres) then
                  check (c.bname ^ ": skip deterministic outcome") false
            | None -> ()));
        if rep <= 3 || rep = c.reps then begin
          Printf.printf
            "BENCH_REP case=%s impl=dense rep=%d cpu_s=%.9f minor_words=%.0f major_words=%.0f promoted_words=%.0f allocated_bytes=%.0f\n%!"
            c.bname rep
            dm.cpu dm.minor_words dm.major_words dm.promoted_words dm.alloc_bytes;
          Printf.printf
            "BENCH_REP case=%s impl=skip rep=%d cpu_s=%.9f minor_words=%.0f major_words=%.0f promoted_words=%.0f allocated_bytes=%.0f\n%!"
            c.bname rep sm.cpu sm.minor_words sm.major_words sm.promoted_words
            sm.alloc_bytes
        end
      done;
      (match !dense_out_ref, !skip_out_ref with
       | Some a, Some b ->
           check (c.bname ^ ": shipped zero-skip matches dense outcome")
             (same_outcome a b)
       | _ -> check (c.bname ^ ": both implementations produced an outcome") false);
      let best_cpu xs =
        List.fold_left (fun a b -> if b < a then b else a) infinity xs in
      let avg xs = List.fold_left (+.) 0.0 xs /. float_of_int (List.length xs) in
      let dense_cpu = best_cpu !dense_times in
      let skip_cpu = best_cpu !skip_times in
      let dense_best_meas =
        List.fold_left (fun best m ->
            if m.cpu <= best.cpu then m else best) (List.hd !dense_reps) !dense_reps in
      let skip_best_meas =
        List.fold_left (fun best m ->
            if m.cpu <= best.cpu then m else best) (List.hd !skip_reps) !skip_reps in
      let dense_inst = instrumented_lp ~skip:false c.matrix c.rhs c.ncols in
      let skip_inst = instrumented_lp ~skip:true c.matrix c.rhs c.ncols in
      check (c.bname ^ ": dense/skip instrumented outcomes identical")
        (same_outcome dense_inst.outcome skip_inst.outcome);
      check (c.bname ^ ": dense/skip instrumented trace/state identical")
        (dense_inst.iterations = skip_inst.iterations &&
         same_trace dense_inst.trace skip_inst.trace &&
         same_num_matrix dense_inst.final_tab skip_inst.final_tab &&
         same_num_array dense_inst.final_obj skip_inst.final_obj &&
         same_stats dense_inst.stats skip_inst.stats);
      check (c.bname ^ ": instrumented skip matches shipped cmr")
        (match !dense_out_ref with
         | Some d -> same_outcome d skip_inst.outcome
         | None -> false);
      Printf.printf
        "BENCH_SUMMARY case=%s kind=%s rows=%d cols=%d total=%d outcome=%s iterations=%d pivots=%d dense_cpu_min_s=%.9f dense_cpu_avg_s=%.9f skip_cpu_min_s=%.9f skip_cpu_avg_s=%.9f speedup=%.4f dense_alloc_bytes=%.0f skip_alloc_bytes=%.0f alloc_ratio=%.4f dense_minor_words=%.0f skip_minor_words=%.0f dense_major_words=%.0f skip_major_words=%.0f dense_promoted_words=%.0f skip_promoted_words=%.0f dense_update_slots=%d skip_update_slots=%d zero_update_skips=%d dense_norm_divs=%d skip_norm_divs=%d norm_zero_skips=%d dense_nonzero_mults=%d skip_nonzero_mults=%d\n%!"
        c.bname c.bkind rows c.ncols (c.ncols + rows)
        (match dense_inst.outcome with
         | Ok None -> "infeasible"
         | Ok (Some _) -> "feasible"
         | Error s -> "failure:" ^ s)
        dense_inst.iterations dense_inst.stats.pivots
        dense_cpu (avg !dense_times) skip_cpu (avg !skip_times)
        (let da = avg !dense_times and sa = avg !skip_times in
         if sa > 0.0 then da /. sa else infinity)
        dense_best_meas.alloc_bytes skip_best_meas.alloc_bytes
        (if skip_best_meas.alloc_bytes > 0.0 then
           dense_best_meas.alloc_bytes /. skip_best_meas.alloc_bytes
         else infinity)
        dense_best_meas.minor_words skip_best_meas.minor_words
        dense_best_meas.major_words skip_best_meas.major_words
        dense_best_meas.promoted_words skip_best_meas.promoted_words
        dense_inst.stats.update_slots skip_inst.stats.update_slots
        skip_inst.stats.zero_update_skips
        dense_inst.stats.norm_divs skip_inst.stats.norm_divs
        skip_inst.stats.norm_zero_skips
        dense_inst.stats.nonzero_mults skip_inst.stats.nonzero_mults;
      ignore dense_out_ref; ignore skip_out_ref
    ) cases;
  (* Iteration-limited control: same refusal branch with a small budget. *)
  (let rows = gen_sparse_rows 10 25 3 2 909 in
   let matrix = mat_of_int_arrays rows in
   let rhs = nums_of_int_array (Array.init 10 (fun r ->
       if r = 0 then 1 else 0)) in
   let dm, dres = measure_once (fun () ->
       instrumented_lp ~skip:false ~prefix:"FWD_CERT" ~max_iterations:2
         matrix rhs 25) in
   let sm, sres = measure_once (fun () ->
       instrumented_lp ~skip:true ~prefix:"FWD_CERT" ~max_iterations:2
         matrix rhs 25) in
   check "iteration_limited: both refused with identical message and trace"
     (same_outcome dres.outcome sres.outcome &&
      same_outcome dres.outcome
        (Error "FWD_CERT: simplex iteration budget exceeded") &&
      dres.iterations = sres.iterations &&
      same_trace dres.trace sres.trace);
   Printf.printf
     "BENCH_SUMMARY case=iteration_limited_10x25 kind=iteration-limited rows=10 cols=25 total=35 outcome=%s iterations=%d pivots=%d dense_cpu_min_s=%.9f dense_cpu_avg_s=%.9f skip_cpu_min_s=%.9f skip_cpu_avg_s=%.9f speedup=%.4f dense_alloc_bytes=%.0f skip_alloc_bytes=%.0f alloc_ratio=%.4f dense_minor_words=%.0f skip_minor_words=%.0f dense_major_words=%.0f skip_major_words=%.0f dense_promoted_words=%.0f skip_promoted_words=%.0f dense_update_slots=%d skip_update_slots=%d zero_update_skips=%d dense_norm_divs=%d skip_norm_divs=%d norm_zero_skips=%d dense_nonzero_mults=%d skip_nonzero_mults=%d\n%!"
     (match dres.outcome with
      | Ok None -> "infeasible"
      | Ok (Some _) -> "feasible"
      | Error s -> "failure:" ^ s)
     dres.iterations dres.stats.pivots
     dm.cpu dm.cpu sm.cpu sm.cpu
     (if sm.cpu > 0.0 then dm.cpu /. sm.cpu else infinity)
     dm.alloc_bytes sm.alloc_bytes
     (if sm.alloc_bytes > 0.0 then dm.alloc_bytes /. sm.alloc_bytes else infinity)
     dm.minor_words sm.minor_words dm.major_words sm.major_words
     dm.promoted_words sm.promoted_words
     dres.stats.update_slots sres.stats.update_slots
     sres.stats.zero_update_skips dres.stats.norm_divs sres.stats.norm_divs
     sres.stats.norm_zero_skips dres.stats.nonzero_mults
     sres.stats.nonzero_mults);
  Printf.printf "#   SIMPLEX_ZERO_SKIP_BENCH_OK cases=%d checks=%d failures=%d\n%!"
    !n_done !checks !failures;;
if !failures <> 0 then exit 1;;
