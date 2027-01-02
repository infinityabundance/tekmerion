(* T11.151.6 driver: differential and property checks for the generic
   construction-time optimisations added to tools/bridge_fwd_mont.ml:
   - fwd_setify matches HOL Light's setify exactly (same order, no dups);
   - fwd_balanced_combine preserves leaf order, uses n-1 combinations and
     is logarithmic-depth balanced;
   - fwd_floor_div_num / fwd_ceil_div_num / fwd_exact_div_num agree with
     the Num reference operations on integer and rational inputs;
   - fwd_narrow_feasible_pins agrees with fwd_cert_interval_narrow on
     generated small integer systems, including cache hits and fallback pins.
   No target, modulus or routine name is used. *)

let check6 = ref 0;;
let fail6 = ref 0;;
let note6 name ok =
  incr check6;
  if not ok then begin
    incr fail6;
    Printf.printf "FAIL %s\n%!" name
  end;;
let guard6 name f =
  incr check6;
  (try
     if not (f ()) then begin
       incr fail6;
       Printf.printf "FAIL %s\n%!" name
     end
   with e ->
     incr fail6;
     Printf.printf "FAIL %s exception %s\n%!" name (Printexc.to_string e));;
let opt_num_eq a b =
  match a, b with
  | Some x, Some y -> Num.eq_num x y
  | None, None -> true
  | _ -> false;;

(* 1. fwd_setify == setify *)
let ts6 = [mk_var("b",`:int`); mk_var("a",`:int`); `&0:int`;
           mk_var("b",`:int`); mk_var("c",`:int`); `&0:int`;
           mk_var("a",`:int`)];;
guard6 "setify_matches_reference" (fun () ->
  let r1 = fwd_setify ts6 and r2 = setify ts6 in
  List.length r1 = List.length r2 &&
  List.for_all2 (fun x y -> compare x y = 0) r1 r2);;
guard6 "setify_empty" (fun () -> fwd_setify [] = []);;

(* 2. balanced combination properties *)
let comb_calls6 = ref 0;;
let comb6 a b =
  incr comb_calls6;
  (fst a @ fst b, 1 + max (snd a) (snd b));;
let leaves6 n = List.init n (fun i -> ([i], 0));;
guard6 "balanced_empty" (fun () -> fwd_balanced_combine comb6 [] = None);;
guard6 "balanced_singleton" (fun () ->
  match fwd_balanced_combine comb6 [([7], 0)] with
  | Some ([7], 0) -> true | _ -> false);;
List.iter (fun n ->
  guard6 (Printf.sprintf "balanced_order_%d" n) (fun () ->
    comb_calls6 := 0;
    let xs = leaves6 n in
    match fwd_balanced_combine comb6 xs with
    | None -> false
    | Some (ls, dep) ->
        ls = List.init n (fun i -> i) && !comb_calls6 = n - 1 &&
        dep <= (let rec lg k = if k <= 1 then 0 else 1 + lg ((k + 1) / 2) in lg n) + 1))
  [2; 3; 5; 7; 8; 17; 64; 129];;

(* 3. exact floor/ceil/div fast paths vs Num reference *)
let nv6 =
  List.map Num.num_of_int [-17; -7; -3; -2; -1; 0; 1; 2; 3; 7; 17] @
  [Num.div_num (Num.num_of_int 7) (Num.num_of_int 3);
   Num.div_num (Num.num_of_int (-7)) (Num.num_of_int 3);
   Num.div_num (Num.num_of_int 7) (Num.num_of_int (-3));
   Num.div_num (Num.num_of_int (-7)) (Num.num_of_int (-3));
   Num.div_num (Num.num_of_int 1) (Num.num_of_int 4);
   Num.div_num (Num.num_of_int (-1)) (Num.num_of_int 4)];;
List.iter (fun a ->
  List.iter (fun b ->
    guard6 "floor_div_num" (fun () ->
      opt_num_eq
        (try Some (fwd_floor_div_num a b) with _ -> None)
        (try Some (Num.floor_num (Num.div_num a b)) with _ -> None));
    guard6 "ceil_div_num" (fun () ->
      opt_num_eq
        (try Some (fwd_ceil_div_num a b) with _ -> None)
        (try Some (Num.ceiling_num (Num.div_num a b)) with _ -> None));
    guard6 "exact_div_num" (fun () ->
      opt_num_eq
        (try fwd_exact_div_num a b with _ -> None)
        (try
           let q = Num.div_num a b in
           if Num.is_integer_num q then Some q else None
         with _ -> None)))
    nv6) nv6;;

(* 4. pinned narrowing feasibility cache vs reference narrowing *)
let x06 = mk_var("x0",`:int`)
and x16 = mk_var("x1",`:int`)
and x26 = mk_var("x2",`:int`)
and x36 = mk_var("x3",`:int`)
and y06 = mk_var("y0",`:int`);;
let atoms6 = [x06; x16; x26; x36];;
let rst6 = Random.State.make [| 20270102 |];;
let rnd6 lo hi = lo + Random.State.int rst6 (hi - lo + 1);;
let num6 i = Num.num_of_int i;;
let make_bounds6 () =
  List.filter_map (fun a ->
    let kind = rnd6 0 4 in
    let lo = if kind = 0 || kind = 1 then None else Some (num6 (rnd6 (-2) 1)) in
    let hi = if kind = 0 || kind = 2 then None else Some (num6 (rnd6 0 3)) in
    if lo = None && hi = None && rnd6 0 1 = 0 then Some (a, (None, None))
    else Some (a, (lo, hi))) atoms6;;
let make_forms6 () =
  let nr = rnd6 1 4 in
  List.init nr (fun _ ->
    let xs = List.filter_map (fun a ->
      let c = rnd6 (-2) 2 in
      if c = 0 then None else Some (a, num6 c)) atoms6 in
    let xs = if xs = [] then [List.hd atoms6, num6 1] else xs in
    (xs, num6 (rnd6 (-3) 3)));;
let make_pins6 () =
  let k = rnd6 1 3 in
  let rec go j acc =
    if j = 0 then acc
    else
      let a = if rnd6 0 9 = 0 then y06 else List.nth atoms6 (rnd6 0 3) in
      let v = num6 (rnd6 (-2) 3) in
      go (j - 1) ((a, v) :: acc) in
  go k [];;
let run_trial6 () =
  let forms = make_forms6 () in
  let bounds0 = make_bounds6 () in
  let target = x06 in
  List.iter (fun _ ->
    let pins = make_pins6 () in
    let b1 = List.fold_left (fun b (a, v) ->
        fwd_cert_bound_set b a (Some v) (Some v)) bounds0 pins in
    let inf_ref = snd (fwd_cert_interval_narrow forms b1 target) in
    let inf_new = fwd_narrow_feasible_pins forms bounds0 pins in
    note6 "narrow_pins_differential" (inf_ref = inf_new)) [1; 2; 3];;
List.iter (fun _ -> run_trial6 ()) (List.init 60 (fun i -> i));;

Printf.printf "T11_151_6_OPT_OK checks=%d failures=%d\n%!" !check6 !fail6;;
exit 0;;
