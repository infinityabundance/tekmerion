open Hol_lib;;
open Hol_loader;;
let wb = Sys.word_size / 8;;
let gb words = (float_of_int words *. float_of_int wb) /. (1024.0*.1024.0*.1024.0);;
let mem_gb () = gb (Gc.quick_stat ()).Gc.live_words;;
let full_gb () = gb (Gc.stat ()).Gc.live_words;;
let heap_gb () = gb (Gc.quick_stat ()).Gc.heap_words;;
let lit k = mk_comb(`int_of_num:num->int`, mk_numeral (Num.num_of_int k));;
let v k = mk_var("p" ^ string_of_int k, `:int`);;
let le a b = mk_binop `(<=):int->int->bool` a b;;
let sub a b = mk_binop `(-):int->int->int` a b;;
let make nvars =
  let vars = List.init nvars (fun i -> v i) in
  let bounds = List.concat (List.map (fun x -> [ASSUME (le (lit 0) x); ASSUME (le x (lit 5))]) vars) in
  let pairs = List.concat (List.init nvars (fun i ->
      List.init nvars (fun j ->
        if i = j then [] else [ASSUME (le (sub (List.nth vars i) (List.nth vars j)) (lit 1))]))) in
  let assms = bounds @ List.concat pairs in
  let goal = mk_eq(List.hd vars, lit 0) in
  itlist (fun a b -> mk_imp(concl a, b)) assms goal;;
let tm5 = make 5;;
let fail_once tag =
  let t0 = Sys.time () in
  let len = ref (-1) in
  let out = try ignore (prove(tm5, INT_ARITH_TAC)); "proved"
    with Failure s -> len := String.length s; "Failure" in
  Printf.printf "CASE %s outcome=%s wall=%.3f fail_len=%d quick_gb=%.3f heap_gb=%.3f\n%!"
    tag out (Sys.time () -. t0) !len (mem_gb()) (heap_gb());;
ignore (Gc.full_major ());;
Printf.printf "START quick_gb=%.3f heap_gb=%.3f\n%!" (mem_gb()) (heap_gb());;
fail_once "first_no_gc";;
fail_once "second_no_gc";;
ignore (Gc.full_major ());;
Printf.printf "AFTER_FULL quick_gb=%.3f\n%!" (mem_gb());;
fail_once "third_after_gc";;
ignore (Gc.full_major ());;
Printf.printf "END_FULL quick_gb=%.3f\n%!" (mem_gb());;
exit 0;;
