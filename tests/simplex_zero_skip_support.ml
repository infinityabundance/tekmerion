(* Driver for tests/simplex_zero_skip_selftest.sh (T11.141.1).
 *
 * The shell script prepends tests/simplex_zero_skip_shim.ml and the three
 * production `*_cert_lp_feasible' functions extracted verbatim from
 * tools/bridge_cmul.ml, tools/bridge_fwd_mont.ml and tools/bridge.ml.
 *
 * It differentially compares:
 *   - the shipped zero-skipping implementations in all three bridges;
 *   - an embedded dense reference implementation of the original algorithm
 *     (identical pivot selection, ratio test, Bland transition at iteration
 *     2000, max_iterations 20000, sign/rhs handling, basis update and
 *     primal replay, with only the row-update loops left dense);
 *   - instrumented dense and zero-skipping copies that expose the pivot
 *     trace, final tableau, reduced costs, iteration count and work counters.
 *
 * Every check below uses exact `Num' rationals, no floating point. *)

let failures = ref 0;;
let checks = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let starts_with p s =
  let n = String.length p in
  String.length s >= n && String.sub s 0 n = p;;

let i k = Num.num_of_int k;;

(* ------------------------------------------------------------------------- *)
(* Exact outcome / message helpers.                                          *)
(* ------------------------------------------------------------------------- *)

type lp_outcome = (Num.num array option, string) result;;

let same_num_array a b =
  Array.length a = Array.length b &&
  let ok = ref true in
  for k = 0 to Array.length a - 1 do
    if not (Num.eq_num a.(k) b.(k)) then ok := false
  done;
  !ok;;

let same_num_matrix a b =
  Array.length a = Array.length b &&
  let ok = ref true in
  for r = 0 to Array.length a - 1 do
    if not (same_num_array a.(r) b.(r)) then ok := false
  done;
  !ok;;

let same_int_array a b =
  Array.length a = Array.length b &&
  let ok = ref true in
  for k = 0 to Array.length a - 1 do
    if a.(k) <> b.(k) then ok := false
  done;
  !ok;;

let same_outcome a b =
  match a, b with
  | Ok None, Ok None -> true
  | Ok (Some x), Ok (Some y) -> same_num_array x y
  | Error x, Error y -> x = y
  | _ -> false;;

let outcome_string = function
  | Ok None -> "infeasible"
  | Ok (Some z) ->
      "feasible(" ^ String.concat ";" (Array.to_list (Array.map Num.string_of_num z)) ^ ")"
  | Error s -> "failure(" ^ s ^ ")";;

let run_prod f matrix rhs ncols =
  try Ok (f matrix rhs ncols) with Failure s -> Error s;;

let reproject_msg from_prefix to_prefix msg =
  let p = from_prefix ^ ":" in
  if starts_with p msg then
    to_prefix ^ String.sub msg (String.length from_prefix)
        (String.length msg - String.length from_prefix)
  else msg;;

(* ------------------------------------------------------------------------- *)
(* Dense reference implementation of the original algorithm.                 *)
(*                                                                           *)
(* This is the pre-T11.141.1 row update verbatim: every pivot row entry is  *)
(* divided by `piv', and every active constraint/objective row updates all  *)
(* columns `0..total' / `0..total-1' without skipping zero pivot-row terms.  *)
(* ------------------------------------------------------------------------- *)

let dense_lp_feasible ?(prefix = "CMR_CERT") ?(max_iterations = 20000)
    matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith (prefix ^ ": simplex matrix/rhs row mismatch");
  if m = 0 then Some (Array.make ncols num_0) else begin
    let total = ncols + m in
    let tab = Array.init m (fun row_i ->
      let row = Array.make (total + 1) num_0 in
      let neg = Num.lt_num rhs.(row_i) num_0 in
      for j = 0 to ncols - 1 do
        let v = matrix.(row_i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + row_i) <- num_1;
      row.(total) <- if neg then Num.minus_num rhs.(row_i) else rhs.(row_i);
      row) in
    let basis = Array.init m (fun row_i -> ncols + row_i) in
    let obj = Array.make total num_0 in
    for j = 0 to ncols - 1 do
      let s = ref num_0 in
      for row_i = 0 to m - 1 do s := Num.add_num !s tab.(row_i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        let best = ref num_0 in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) num_0 then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith (prefix ^ ": simplex iteration budget exceeded");
        let e = !enter in
        let leave = ref (-1) and best = ref num_0 in
        for row_i = 0 to m - 1 do
          let c = tab.(row_i).(e) in
          if Num.lt_num num_0 c then begin
            let theta = Num.div_num tab.(row_i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(row_i) < basis.(!leave)) then begin
              best := theta; leave := row_i
            end
          end
        done;
        if !leave < 0 then
          failwith (prefix ^ ": simplex ratio-test failure");
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        for row_i = 0 to m - 1 do
          if row_i <> l then begin
            let fac = tab.(row_i).(e) in
            if not (Num.eq_num fac num_0) then
              for q = 0 to total do
                tab.(row_i).(q) <-
                  Num.sub_num tab.(row_i).(q) (Num.mult_num fac tab.(l).(q))
              done
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac num_0) then
          for q = 0 to total - 1 do
            obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q))
          done;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    let value = ref num_0 in
    for row_i = 0 to m - 1 do
      if basis.(row_i) >= ncols then
        value := Num.add_num !value tab.(row_i).(total)
    done;
    if not (Num.eq_num !value num_0) then None else begin
      let z = Array.make ncols num_0 in
      for row_i = 0 to m - 1 do
        if basis.(row_i) < ncols then z.(basis.(row_i)) <- tab.(row_i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) num_0 then
          failwith (prefix ^ ": negative solution entry")
      done;
      for row_i = 0 to m - 1 do
        let s = ref num_0 in
        for j = 0 to ncols - 1 do
          let a = matrix.(row_i).(j) in
          if not (Num.eq_num a num_0) && not (Num.eq_num z.(j) num_0) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(row_i)) then
          failwith (prefix ^ ": simplex primal replay mismatch")
      done;
      Some z
    end
  end;;

(* ------------------------------------------------------------------------- *)
(* Uninstrumented zero-skipping reference (same code as the bridge patch).   *)
(* ------------------------------------------------------------------------- *)

let skip_lp_feasible ?(prefix = "CMR_CERT") ?(max_iterations = 20000)
    matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith (prefix ^ ": simplex matrix/rhs row mismatch");
  if m = 0 then Some (Array.make ncols num_0) else begin
    let total = ncols + m in
    let tab = Array.init m (fun row_i ->
      let row = Array.make (total + 1) num_0 in
      let neg = Num.lt_num rhs.(row_i) num_0 in
      for j = 0 to ncols - 1 do
        let v = matrix.(row_i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + row_i) <- num_1;
      row.(total) <- if neg then Num.minus_num rhs.(row_i) else rhs.(row_i);
      row) in
    let basis = Array.init m (fun row_i -> ncols + row_i) in
    let obj = Array.make total num_0 in
    for j = 0 to ncols - 1 do
      let s = ref num_0 in
      for row_i = 0 to m - 1 do s := Num.add_num !s tab.(row_i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        let best = ref num_0 in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) num_0 then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith (prefix ^ ": simplex iteration budget exceeded");
        let e = !enter in
        let leave = ref (-1) and best = ref num_0 in
        for row_i = 0 to m - 1 do
          let c = tab.(row_i).(e) in
          if Num.lt_num num_0 c then begin
            let theta = Num.div_num tab.(row_i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(row_i) < basis.(!leave)) then begin
              best := theta; leave := row_i
            end
          end
        done;
        if !leave < 0 then
          failwith (prefix ^ ": simplex ratio-test failure");
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          if not (Num.eq_num tab.(l).(q) num_0) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) num_0) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for row_i = 0 to m - 1 do
          if row_i <> l then begin
            let fac = tab.(row_i).(e) in
            if not (Num.eq_num fac num_0) then
              List.iter (fun q ->
                  tab.(row_i).(q) <-
                    Num.sub_num tab.(row_i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac num_0) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    let value = ref num_0 in
    for row_i = 0 to m - 1 do
      if basis.(row_i) >= ncols then
        value := Num.add_num !value tab.(row_i).(total)
    done;
    if not (Num.eq_num !value num_0) then None else begin
      let z = Array.make ncols num_0 in
      for row_i = 0 to m - 1 do
        if basis.(row_i) < ncols then z.(basis.(row_i)) <- tab.(row_i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) num_0 then
          failwith (prefix ^ ": negative solution entry")
      done;
      for row_i = 0 to m - 1 do
        let s = ref num_0 in
        for j = 0 to ncols - 1 do
          let a = matrix.(row_i).(j) in
          if not (Num.eq_num a num_0) && not (Num.eq_num z.(j) num_0) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(row_i)) then
          failwith (prefix ^ ": simplex primal replay mismatch")
      done;
      Some z
    end
  end;;

(* ------------------------------------------------------------------------- *)
(* Instrumented dense / zero-skipping copies for trace and state parity.     *)
(*                                                                           *)
(* Both modes share the exact pivot selection, ratio test, Bland transition  *)
(* and termination logic.  The objective array is allocated with one extra   *)
(* sentinel slot at index `total' (the RHS column position) so we can assert *)
(* that the objective update never touches the RHS column.                   *)
(* ------------------------------------------------------------------------- *)

type lp_stats = {
  pivots : int;
  norm_divs : int;
  norm_zero_skips : int;
  dense_update_slots : int;
  update_slots : int;
  zero_update_skips : int;
  nonzero_mults : int;
};;

type lp_result = {
  outcome : lp_outcome;
  iterations : int;
  trace : (int * int * int * int array) list;
  final_tab : Num.num array array;
  final_obj : Num.num array;
  final_basis : int array;
  obj_rhs_untouched : bool;
  stats : lp_stats;
};;

let same_trace a b =
  List.length a = List.length b &&
  List.for_all2 (fun (i1, e1, l1, b1) (i2, e2, l2, b2) ->
      i1 = i2 && e1 = e2 && l1 = l2 && same_int_array b1 b2) a b;;

(* Stats that must agree between the dense and zero-skipping modes: same  *)
(* pivots, same conceptual dense slot count, same number of zero entries  *)
(* observed/skipped, and same nonzero multiplications.  The actual        *)
(* update_slots and normalization divisions intentionally differ.        *)
let same_stats a b =
  a.pivots = b.pivots &&
  a.norm_zero_skips = b.norm_zero_skips &&
  a.dense_update_slots = b.dense_update_slots &&
  a.zero_update_skips = b.zero_update_skips &&
  a.nonzero_mults = b.nonzero_mults;;

let instrumented_lp ~skip ?(prefix = "CMR_CERT") ?(max_iterations = 20000)
    matrix rhs ncols =
  let pivots = ref 0 in
  let norm_divs = ref 0 in
  let norm_zero_skips = ref 0 in
  let dense_update_slots = ref 0 in
  let update_slots = ref 0 in
  let zero_update_skips = ref 0 in
  let nonzero_mults = ref 0 in
  let trace = ref [] in
  let failure = ref None in
  let outcome = ref None in
  let iterations = ref 0 in
  let final_tab = ref [||] in
  let final_obj = ref [||] in
  let final_basis = ref [||] in
  let obj_rhs_touched = ref false in
  (try
     let m = Array.length matrix in
     if Array.length rhs <> m then
       failwith (prefix ^ ": simplex matrix/rhs row mismatch");
     if m = 0 then outcome := Some (Some (Array.make ncols num_0))
     else begin
       let total = ncols + m in
       let tab = Array.init m (fun row_i ->
         let row = Array.make (total + 1) num_0 in
         let neg = Num.lt_num rhs.(row_i) num_0 in
         for j = 0 to ncols - 1 do
           let v = matrix.(row_i).(j) in
           row.(j) <- if neg then Num.minus_num v else v
         done;
         row.(ncols + row_i) <- num_1;
         row.(total) <- if neg then Num.minus_num rhs.(row_i) else rhs.(row_i);
         row) in
       let basis = Array.init m (fun row_i -> ncols + row_i) in
       let obj = Array.make (total + 1) num_0 in
       let obj_rhs_sentinel = Num.num_of_int 123456789 in
       obj.(total) <- obj_rhs_sentinel;
       for j = 0 to ncols - 1 do
         let s = ref num_0 in
         for row_i = 0 to m - 1 do s := Num.add_num !s tab.(row_i).(j) done;
         obj.(j) <- Num.minus_num !s
       done;
       let rec loop () =
         let enter = ref (-1) in
         if !iterations < 2000 then begin
           let best = ref num_0 in
           for j = 0 to total - 1 do
             if Num.lt_num obj.(j) !best then begin
               best := obj.(j); enter := j
             end
           done
         end else begin
           let j = ref 0 in
           while !enter < 0 && !j < total do
             if Num.lt_num obj.(!j) num_0 then enter := !j;
             incr j
           done
         end;
         if !enter >= 0 then begin
           incr iterations;
           if !iterations > max_iterations then
             failwith (prefix ^ ": simplex iteration budget exceeded");
           let e = !enter in
           let leave = ref (-1) and best = ref num_0 in
           for row_i = 0 to m - 1 do
             let c = tab.(row_i).(e) in
             if Num.lt_num num_0 c then begin
               let theta = Num.div_num tab.(row_i).(total) c in
               if !leave < 0 || Num.lt_num theta !best ||
                  (Num.eq_num theta !best && basis.(row_i) < basis.(!leave)) then begin
                 best := theta; leave := row_i
               end
             end
           done;
           if !leave < 0 then
             failwith (prefix ^ ": simplex ratio-test failure");
           let l = !leave in
           let piv = tab.(l).(e) in
           if skip then begin
             for q = 0 to total do
               if Num.eq_num tab.(l).(q) num_0 then
                 incr norm_zero_skips
               else begin
                 incr norm_divs;
                 tab.(l).(q) <- Num.div_num tab.(l).(q) piv
               end
             done
           end else begin
             for q = 0 to total do
               incr norm_divs;
               if Num.eq_num tab.(l).(q) num_0 then incr norm_zero_skips;
               tab.(l).(q) <- Num.div_num tab.(l).(q) piv
             done
           end;
           let nz_all = ref [] and nz_obj = ref [] in
           for q = total downto 0 do
             if not (Num.eq_num tab.(l).(q) num_0) then begin
               nz_all := q :: !nz_all;
               if q < total then nz_obj := q :: !nz_obj
             end
           done;
           let nz_all = !nz_all and nz_obj = !nz_obj in
           let nz_all_len = List.length nz_all in
           let nz_obj_len = List.length nz_obj in
           for row_i = 0 to m - 1 do
             if row_i <> l then begin
               let fac = tab.(row_i).(e) in
               if not (Num.eq_num fac num_0) then begin
                 dense_update_slots := !dense_update_slots + (total + 1);
                 if skip then begin
                   update_slots := !update_slots + nz_all_len;
                   nonzero_mults := !nonzero_mults + nz_all_len;
                   zero_update_skips :=
                     !zero_update_skips + ((total + 1) - nz_all_len);
                   List.iter (fun q ->
                       tab.(row_i).(q) <-
                         Num.sub_num tab.(row_i).(q)
                           (Num.mult_num fac tab.(l).(q)))
                     nz_all
                 end else begin
                   for q = 0 to total do
                     if Num.eq_num tab.(l).(q) num_0 then
                       incr zero_update_skips
                     else
                       incr nonzero_mults;
                     tab.(row_i).(q) <-
                       Num.sub_num tab.(row_i).(q)
                         (Num.mult_num fac tab.(l).(q))
                   done;
                   update_slots := !update_slots + (total + 1)
                 end
               end
             end
           done;
           let fac = obj.(e) in
           if not (Num.eq_num fac num_0) then begin
             dense_update_slots := !dense_update_slots + total;
             if skip then begin
               update_slots := !update_slots + nz_obj_len;
               nonzero_mults := !nonzero_mults + nz_obj_len;
               zero_update_skips :=
                 !zero_update_skips + (total - nz_obj_len);
               List.iter (fun q ->
                   if q >= total then obj_rhs_touched := true;
                   obj.(q) <- Num.sub_num obj.(q)
                     (Num.mult_num fac tab.(l).(q)))
                 nz_obj
             end else begin
               for q = 0 to total - 1 do
                 if Num.eq_num tab.(l).(q) num_0 then
                   incr zero_update_skips
                 else
                   incr nonzero_mults;
                 obj.(q) <- Num.sub_num obj.(q)
                   (Num.mult_num fac tab.(l).(q))
               done;
               update_slots := !update_slots + total
             end
           end;
           basis.(l) <- e;
           incr pivots;
           trace := (!iterations, e, l, Array.copy basis) :: !trace;
           loop ()
         end in
       loop ();
       if not (Num.eq_num obj.(total) obj_rhs_sentinel) then
         obj_rhs_touched := true;
       final_tab := tab;
       final_obj := Array.sub obj 0 total;
       final_basis := Array.copy basis;
       let value = ref num_0 in
       for row_i = 0 to m - 1 do
         if basis.(row_i) >= ncols then
           value := Num.add_num !value tab.(row_i).(total)
       done;
       if not (Num.eq_num !value num_0) then outcome := Some None
       else begin
         let z = Array.make ncols num_0 in
         for row_i = 0 to m - 1 do
           if basis.(row_i) < ncols then
             z.(basis.(row_i)) <- tab.(row_i).(total)
         done;
         for j = 0 to ncols - 1 do
           if Num.lt_num z.(j) num_0 then
             failwith (prefix ^ ": negative solution entry")
         done;
         for row_i = 0 to m - 1 do
           let s = ref num_0 in
           for j = 0 to ncols - 1 do
             let a = matrix.(row_i).(j) in
             if not (Num.eq_num a num_0) && not (Num.eq_num z.(j) num_0) then
               s := Num.add_num !s (Num.mult_num a z.(j))
           done;
           if not (Num.eq_num !s rhs.(row_i)) then
             failwith (prefix ^ ": simplex primal replay mismatch")
         done;
         outcome := Some (Some z)
       end
     end
   with Failure s -> failure := Some s);
  let resolved_outcome =
    match !failure with
    | Some s -> Error s
    | None ->
        (match !outcome with
         | Some o -> Ok o
         | None -> Error "INTERNAL: no simplex outcome") in
  { outcome = resolved_outcome;
    iterations = !iterations;
    trace = List.rev !trace;
    final_tab = !final_tab;
    final_obj = !final_obj;
    final_basis = !final_basis;
    obj_rhs_untouched = not !obj_rhs_touched;
    stats =
      { pivots = !pivots;
        norm_divs = !norm_divs;
        norm_zero_skips = !norm_zero_skips;
        dense_update_slots = !dense_update_slots;
        update_slots = !update_slots;
        zero_update_skips = !zero_update_skips;
        nonzero_mults = !nonzero_mults } };;

(* ------------------------------------------------------------------------- *)
(* Deterministic case construction.                                          *)
(* ------------------------------------------------------------------------- *)

let mat_of_ints rows =
  Array.of_list (List.map (fun row ->
      Array.of_list (List.map i row)) rows);;

let nums_of_ints xs = Array.of_list (List.map i xs);;

let mat_of_int_arrays rows = Array.map (fun row -> Array.map i row) rows;;
let nums_of_int_array xs = Array.map i xs;;

type lp_case = {
  cname : string;
  ckind : string;
  matrix : Num.num array array;
  rhs : Num.num array;
  ncols : int;
};;

let mk_case cname ckind rows rhs ncols =
  { cname; ckind; matrix = mat_of_ints rows; rhs = nums_of_ints rhs; ncols };;

(* Deterministic linear congruential generator (Numerical Recipes constants). *)
type rng = { mutable state : int };;

let rng_make seed = { state = seed land 0x7fffffff };;
let rng_next r =
  r.state <- (r.state * 1103515245 + 12345) land 0x7fffffff;
  r.state;;
let rng_range r lo hi =
  let span = hi - lo + 1 in
  lo + (rng_next r mod span);;

let gen_sparse_rows m ncols support maxv seed =
  let r = rng_make seed in
  let rows = Array.init m (fun _ -> Array.make ncols 0) in
  for j = 0 to ncols - 1 do
    let chosen = ref [] in
    let attempts = ref 0 in
    while List.length !chosen < support && !attempts < 8 * support do
      incr attempts;
      let row_i = rng_range r 0 (m - 1) in
      if not (List.mem row_i !chosen) then chosen := row_i :: !chosen
    done;
    List.iter (fun row_i ->
        let v = rng_range r (-maxv) maxv in
        rows.(row_i).(j) <- (if v = 0 then 1 else v)) !chosen
  done;
  rows;;

let gen_feasible_sparse m ncols support maxv seed =
  let rows = gen_sparse_rows m ncols support maxv seed in
  let r = rng_make (seed + 977) in
  let z0 = Array.init ncols (fun j ->
      if j mod 3 = 0 then rng_range r 0 3 else 0) in
  let rhs = Array.init m (fun row_i ->
      let s = ref 0 in
      for j = 0 to ncols - 1 do
        s := !s + rows.(row_i).(j) * z0.(j)
      done;
      !s) in
  rows, rhs, z0;;
