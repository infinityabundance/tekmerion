(* Driver for tests/t11_151_4_exact_lp_selftest.sh (T11.151.4).
 *
 * Differentially tests the new exact fraction-free Phase-I simplex
 * `fwd_cert_lp_feasible_int' (per-row positive integer denominators over
 * Big_int, exact gcd reduction, deterministic fallback) against the
 * verbatim rational reference `fwd_cert_lp_feasible' and the shipped fast
 * rational solver `fwd_cert_lp_feasible_fast' extracted from
 * tools/bridge_fwd_mont.ml.
 *
 * For every case it checks:
 *   - the Some/None/error verdict matches the verbatim reference;
 *   - a feasible solution is exactly equal to the reference solution;
 *   - the solution replays `A z = rhs' and `z >= 0' exactly;
 *   - the solver is deterministic across repeated calls;
 *   - rational matrix entries take the deterministic fallback to the
 *     reference (never treated as infeasibility), while integer inputs
 *     (and the row-mismatch error) do not take the fallback.
 *
 * All arithmetic is exact `Num' / `Big_int'; no floating point. *)

let failures = ref 0;;
let checks = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let n = Num.num_of_int;;
let pow_int base exp = Num.num_of_big_int (Big_int.power_int_positive_int base exp);;

type case_ = {
  cname : string;
  ckind : string;  (* "feasible" | "infeasible" | "rational" | "large" |
                      "mismatch" | "random" | ... *)
  matrix : Num.num array array;
  rhs : Num.num array;
  ncols : int;
};;

let nums_of_ints xs = Array.of_list (List.map n xs);;
let mat_of_ints rows = Array.of_list (List.map nums_of_ints rows);;

let mk_case cname ckind rows rhs ncols =
  { cname; ckind;
    matrix = mat_of_ints rows; rhs = nums_of_ints rhs; ncols };;

let mk_case_num cname ckind matrix rhs ncols =
  { cname; ckind; matrix; rhs; ncols };;

type outcome = (Num.num array option, string) result;;

let run f matrix rhs ncols =
  try Ok (f matrix rhs ncols) with Failure s -> Error s;;

let verdict = function
  | Ok None -> "infeasible"
  | Ok (Some _) -> "feasible"
  | Error s -> "error:" ^ s;;

let same_solution a b =
  Array.length a = Array.length b &&
  let ok = ref true in
  for j = 0 to Array.length a - 1 do
    if not (Num.eq_num a.(j) b.(j)) then ok := false
  done;
  !ok;;

let primal_valid matrix rhs z =
  let m = Array.length matrix in
  let ok = ref true in
  if Array.length rhs <> m then ok := false;
  for j = 0 to Array.length z - 1 do
    if Num.sign_num z.(j) < 0 then ok := false
  done;
  for i = 0 to m - 1 do
    let s = ref fwd_zero in
    for j = 0 to Array.length z - 1 do
      let a =
        if j < Array.length matrix.(i) then matrix.(i).(j)
        else begin ok := false; fwd_zero end in
      s := Num.add_num !s (Num.mult_num a z.(j))
    done;
    if i < Array.length rhs && not (Num.eq_num !s rhs.(i)) then ok := false
  done;
  !ok;;

let check_case c =
  let r_ref = run fwd_cert_lp_feasible c.matrix c.rhs c.ncols in
  let fb0 = fwd_stat_count "lp_free_fallback" in
  let r_int = run fwd_cert_lp_feasible_int c.matrix c.rhs c.ncols in
  let fb1 = fwd_stat_count "lp_free_fallback" in
  let r_fast = run fwd_cert_lp_feasible_fast c.matrix c.rhs c.ncols in
  check (c.cname ^ ": verdict matches verbatim reference")
    (verdict r_ref = verdict r_int);
  check (c.cname ^ ": fast/reference agree")
    (match r_ref, r_fast with
     | Ok None, Ok None -> true
     | Ok (Some a), Ok (Some b) -> same_solution a b
     | Error a, Error b -> a = b
     | _ -> false);
  (match r_ref, r_int with
   | Ok (Some zr), Ok (Some zi) ->
       check (c.cname ^ ": exact solution vector identical to reference")
         (same_solution zr zi);
       check (c.cname ^ ": solution length equals ncols")
         (Array.length zi = c.ncols);
       check (c.cname ^ ": exact primal replay Ax=rhs and x>=0")
         (primal_valid c.matrix c.rhs zi);
       check (c.cname ^ ": deterministic across repeated calls")
         (match run fwd_cert_lp_feasible_int c.matrix c.rhs c.ncols with
          | Ok (Some z2) -> same_solution zi z2
          | _ -> false)
   | Ok None, Ok None -> ()
   | Error a, Error b ->
       check (c.cname ^ ": identical failure message") (a = b)
   | _ -> ());
  (if c.ckind = "rational" then
     check (c.cname ^ ": rational input took deterministic fallback")
       (fb1 = fb0 + 1)
   else if c.ckind = "mismatch" then
     check (c.cname ^ ": row mismatch does not take fallback")
       (fb1 = fb0)
   else
     match r_int with
     | Error _ -> ()  (* genuine solver failure; fallback then re-raises *)
     | _ ->
         check (c.cname ^ ": exact integer input solved without fallback")
           (fb1 = fb0));
  ();;

let hand_cases () =
  let feasible_simple =
    mk_case "feasible_1x2" "feasible" [[1; 1]] [2] 2 in
  let feasible_empty =
    mk_case "feasible_empty_0rows" "feasible" [] [] 3 in
  let infeasible_negative_rhs =
    mk_case "infeasible_negative_rhs" "infeasible" [[1; 1]] [-1] 2 in
  let infeasible_conflict =
    mk_case "infeasible_conflicting_rows" "infeasible"
      [[1; 0]; [1; 0]] [1; 2] 2 in
  let degenerate_duplicate =
    mk_case "degenerate_duplicate_rows" "infeasible"
      [[1; 1]; [1; 1]] [1; 1] 2 in
  let degenerate_zero_rhs =
    mk_case "degenerate_zero_rhs" "infeasible" [[1; 1]] [0] 2 in
  let zero_row =
    mk_case "zero_row" "feasible" [[0; 0]; [1; 1]] [0; 3] 2 in
  let proportional_columns =
    mk_case "proportional_columns" "feasible"
      [[1; 2; 3; 6]] [6] 4 in
  let proportional_columns_neg =
    mk_case "proportional_columns_neg" "feasible"
      [[1; -2; 3; -6]] [6] 4 in
  let negative_entries =
    mk_case "negative_entries" "feasible"
      [[3; -1; 2]; [1; 3; -1]] [1; -2] 3 in
  let degenerate_cycle =
    mk_case "degenerate_cycle_style" "feasible"
      [[1; 1; 1]; [1; -1; 0]; [0; 1; -1]] [0; 0; 0] 3 in
  let square4 =
    mk_case "square_feasible_4x6" "feasible"
      [[1; 0; 1; 0; 1; 0];
       [0; 1; 0; 1; 0; 1];
       [1; 1; 0; 0; 1; 1];
       [0; 0; 1; 1; 0; 0]] [2; 2; 2; 2] 6 in
  let diagonal_rational =
    mk_case "feasible_diag_integer" "feasible"
      [[2; 0]; [0; 3]] [1; 3] 2 in
  let many_rows =
    mk_case "many_rows_feasible_12x5" "feasible"
      [[1; 0; 0; 0; 0]; [0; 1; 0; 0; 0]; [0; 0; 1; 0; 0];
       [0; 0; 0; 1; 0]; [0; 0; 0; 0; 1]; [1; 1; 0; 0; 0];
       [0; 1; 1; 0; 0]; [0; 0; 1; 1; 0]; [0; 0; 0; 1; 1];
       [1; 0; 0; 0; 1]; [1; 1; 1; 0; 0]; [0; 0; 1; 1; 1]]
      [1; 1; 1; 1; 1; 2; 2; 2; 2; 2; 3; 3] 5 in
  let mismatch =
    mk_case_num "mismatch_rhs_length" "mismatch"
      [| [| n 1 |] |] [| n 1; n 2 |] 1 in
  (* Large integer coefficients, feasible with an explicit witness. *)
  let p = pow_int 2 200 and q = pow_int 2 199 in
  let neg = Num.minus_num in
  let large_matrix =
    [| [| p; neg q |]; [| Num.mult_num (n 2) p; q |] |] in
  let z0 = [| n 3; n 5 |] in
  let large_rhs = Array.init 2 (fun i ->
      let s = ref fwd_zero in
      for j = 0 to 1 do
        s := Num.add_num !s
          (Num.mult_num large_matrix.(i).(j) z0.(j))
      done; !s) in
  let large_feasible =
    mk_case_num "large_integer_feasible_2x2" "large"
      large_matrix large_rhs 2 in
  let large_infeasible =
    mk_case_num "large_integer_infeasible_1x2" "large"
      [| [| p; q |] |] [| neg p |] 2 in
  let large_divisible =
    mk_case_num "large_integer_divisible_1x3" "large"
      [| [| p; p; p |] |] [| Num.mult_num (n 3) p |] 3 in
  (* Rational entries: every nonzero rational must take the deterministic
     fallback to the rational reference, and the result must match it. *)
  let half = Num.div_num (n 1) (n 2) in
  let third = Num.div_num (n 1) (n 3) in
  let rational_half =
    mk_case_num "rational_half_1x2" "rational"
      [| [| half; n 1 |] |] [| n 1 |] 2 in
  let rational_negative =
    mk_case_num "rational_negative_1x2" "rational"
      [| [| Num.minus_num half; n 1 |] |] [| n 1 |] 2 in
  let r_big = Num.div_num (n 1) (pow_int 2 100) in
  let r_big2 = Num.div_num (n 1) (pow_int 3 80) in
  let rmat = [| [| r_big; r_big2 |] |] in
  let rz0 = [| n 1; n 2 |] in
  let rrhs = [| Num.add_num r_big (Num.mult_num (n 2) r_big2) |] in
  let rational_large =
    mk_case_num "rational_large_1x2" "rational" rmat rrhs 2 in
  let rational_mixed =
    mk_case_num "rational_mixed_2x3" "rational"
      [| [| half; n 1; third |]; [| n 2; Num.minus_num half; n 1 |] |]
      [| n 2; n 1 |] 3 in
  [ feasible_simple; feasible_empty; infeasible_negative_rhs;
    infeasible_conflict; degenerate_duplicate; degenerate_zero_rhs;
    zero_row; proportional_columns; proportional_columns_neg;
    negative_entries; degenerate_cycle; square4; diagonal_rational;
    many_rows; mismatch; large_feasible; large_infeasible;
    large_divisible; rational_half; rational_negative; rational_large;
    rational_mixed ];;

let gen_random_cases () =
  let state = ref 2463534242 in
  let rnd bound =
    state := (!state * 1103515245 + 12345) land 0x3fffffff;
    !state mod bound in
  let cases = ref [] in
  for k = 1 to 48 do
    let m = 1 + rnd 6 in
    let ncols = 1 + rnd 8 in
    let matrix = Array.init m (fun _ ->
        Array.init ncols (fun _ -> n (rnd 9 - 4))) in
    let rhs = Array.init m (fun i ->
        if k mod 5 = 0 then n (-1 - rnd 3)
        else if k mod 3 = 0 then begin
          let s = ref 0 in
          for j = 0 to ncols - 1 do
            let v = if j mod 2 = 0 then 1 else 0 in
            s := !s + (Num.int_of_num matrix.(i).(j)) * v
          done;
          n !s
        end else n (rnd 9 - 4)) in
    cases := mk_case_num
        (Printf.sprintf "random_%d_m%d_n%d" k m ncols)
        "random" matrix rhs ncols :: !cases
  done;
  List.rev !cases;;

let () =
  let cases = hand_cases () @ gen_random_cases () in
  List.iter (fun c ->
      Printf.printf "# case %s kind=%s rows=%d cols=%d\n%!"
        c.cname c.ckind (Array.length c.matrix) c.ncols;
      check_case c) cases;
  Printf.printf "#   T11_151_4_EXACT_LP_OK checks=%d failures=%d\n%!"
    !checks !failures;;
if !failures <> 0 then exit 1;;
