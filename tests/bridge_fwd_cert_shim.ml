(* Minimal HOL Light shim for tests/bridge_fwd_cert_selftest.sh (T11.123.9).
 *
 * The shell script prepends this file, the block between
 * BEGIN/END FWD_CERT_STANDALONE in tools/bridge_fwd_mont.ml (extracted
 * verbatim), and tests/bridge_fwd_cert_selftest_driver.ml, then runs the
 * result in the pinned HOL Light toplevel.
 *
 * The definitions below are exact copies of the small support layer the
 * standalone block uses from the surrounding bridge:
 *
 *   - tools/bridge.ml: BRIDGE_INT_LE (around 6c), bridge_int_* templates and
 *     bridge_int_lit, bridge_lf_coeff/addc/add/scale/neg/num/of_term,
 *     bridge_mk_imps, bridge_word_width and bridge_finty;
 *   - tools/bridge_fwd_mont.ml: fwd_zero, fwd_one, fwd_two, fwd_pow2 and
 *     fwd_collect_atoms.
 *
 * They are copied rather than loaded because loading the full bridge needs
 * the full bignum X25 library.  If any copied definition changes in its
 * source file, this shim must be updated in the same commit.  The functions
 * under test are the extracted block itself, not copies.
 *)

open Hol_lib;;
open Hol_loader;;

let fwd_zero = Num.num_of_int 0;;
let fwd_one = Num.num_of_int 1;;

(* tools/bridge.ml *)
let BRIDGE_INT_LE a b = mk_comb(mk_comb(`(<=):int->int->bool`, a), b);;

(* tools/bridge.ml, 6c.1 support templates *)
let bridge_int_add_tm = `(+):int->int->int`
and bridge_int_mul_tm = `(*):int->int->int`
and bridge_int_neg_tm = `(--):int->int`
and bridge_int_of_num_tm = `int_of_num:num->int`;;

(* an integer literal, negative ones as `-- &|k|' *)
let bridge_int_lit k =
  let m = mk_comb(bridge_int_of_num_tm, mk_numeral (Num.abs_num k)) in
  if Num.lt_num k num_0 then mk_comb(bridge_int_neg_tm, m) else m;;

(* tools/bridge.ml, 6c.1 sparse exact rational linear forms *)
let bridge_lf_coeff t xs =
  try snd (List.find (fun (u,_) -> aconv u t) xs) with Not_found -> num_0;;

let rec bridge_lf_addc xs t k =
  match xs with
  | [] -> if Num.eq_num k num_0 then [] else [(t,k)]
  | (u,k0)::rest ->
      if aconv u t then
        (let k' = Num.add_num k0 k in
         if Num.eq_num k' num_0 then rest else (u,k')::rest)
      else (u,k0) :: bridge_lf_addc rest t k;;

let bridge_lf_add (xs,c) (ys,d) =
  let xs' = List.fold_left (fun a (t,k) -> bridge_lf_addc a t k) xs ys in
  (xs', Num.add_num c d);;

let bridge_lf_scale k (xs,c) =
  if Num.eq_num k num_0 then ([], num_0)
  else (List.map (fun (t,j) -> (t, Num.mult_num k j)) xs, Num.mult_num k c);;

let bridge_lf_neg f = bridge_lf_scale (Num.minus_num num_1) f;;

let rec bridge_lf_num t =
  match t with
  | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
  | Comb(Const("int_neg",_), u) ->
      (match bridge_lf_num u with
       | Some k -> Some(Num.minus_num k)
       | None -> None)
  | _ -> None;;

let rec bridge_lf_of_term tm =
  match tm with
  | Comb(Comb(Const("int_add",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x y)
       | _ -> None)
  | Comb(Comb(Const("int_sub",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | Comb(Const("int_neg",_),a) ->
      (match bridge_lf_of_term a with Some x -> Some(bridge_lf_neg x) | None -> None)
  | Comb(Comb(Const("int_mul",_),a),b) ->
      (match bridge_lf_num a with
       | Some k -> (match bridge_lf_of_term b with
                    | Some y -> Some(bridge_lf_scale k y) | None -> None)
       | None ->
           (match bridge_lf_num b with
            | Some k -> (match bridge_lf_of_term a with
                         | Some x -> Some(bridge_lf_scale k x) | None -> None)
            | None -> None))
  | Comb(Const("int_of_num",_),n) when is_numeral n -> Some([], dest_numeral n)
  | _ -> Some(([(tm, num_1)], num_0));;

(* tools/bridge.ml, 6c.1: build `sum k_i * x_i + c' as one int term *)
let bridge_lf_term (xs,c) =
  let prods = List.map (fun (t,k) ->
      if Num.eq_num k num_1 then t
      else mk_binop bridge_int_mul_tm (bridge_int_lit k) t) xs in
  let all = if Num.eq_num c num_0 then prods else prods @ [bridge_int_lit c] in
  match all with
  | [] -> bridge_int_lit num_0
  | t::ts -> List.fold_left (fun a b -> mk_binop bridge_int_add_tm a b) t ts;;

(* tools/bridge.ml *)
let bridge_mk_imps sups goal =
  itlist (fun a b -> mk_imp(a,b)) (List.map concl sups) goal;;

let bridge_word_width ty =
  match ty with
  | Tyapp("word",[n]) -> Num.int_of_num (dest_finty n)
  | _ -> failwith "bridge_word_width: not a word type";;

let bridge_finty k = mk_finty (Num.num_of_int k);;

(* tools/bridge_fwd_mont.ml *)
let fwd_two = Num.num_of_int 2;;
let fwd_pow2 k = Num.power_num fwd_two (Num.num_of_int k);;
let fwd_collect_atoms rows =
  setify (List.concat (List.map (fun (_,(xs,_)) -> List.map fst xs) rows));;
