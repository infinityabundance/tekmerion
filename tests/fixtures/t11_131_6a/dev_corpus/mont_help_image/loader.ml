(* generated preloaded Mont_help module by
   research/dev-corpus/mont/gen_mont_help_image.py; do not edit.
   TEKMERION_PRELOADED_IMAGE_MARKER_V1: this preloaded module loads
   marshaled theorem values and bypasses kernel proof replay; it is
   development-corpus only and must not be used for sealed, admitted,
   official-evaluator or reserve captures.
   The non-theorem definitions below are the verbatim committed prefix
   of mont_telescopes.ml.  The theorem bindings are loaded from the
   pinned, deterministically generated kernel image. *)
open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;

(* ---------- term constants ---------- *)
let r_add_tm = `(+) : real -> real -> real`;;
let r_mul_tm = `(*) : real -> real -> real`;;
let r_sub_tm = rator (rator `(&1:real) - (&2:real)`);;
let r_neg_tm = `(--):real->real`;;
let r_pow_tm = rator (rator `(&2:real) pow 2`);;
let r_of_num_tm = rator `(&2:real)`;;
let r_lt_tm = rator (rator `(&1:real) < (&2:real)`);;
let r_le_tm = rator (rator `(&1:real) <= (&2:real)`);;
let num_add_tm = `(+):num->num->num`;;
let num_sub_tm = `(-):num->num->num`;;
let num_mul_tm = `(*):num->num->num`;;
let num_eq_tm = rator (rator `((0:num) = 1)`);;
let num_lt_tm = rator (rator `((0:num) < 1)`);;
let val_tm = rator `val (wzero:int64)`;;
let bitval_tm = rator `bitval (bfalse:bool)`;;
let cond_tm = rator (rator (rator `if (&1:real) = &1 then (v0:real) else (v1:real)`));;

let mont_b = `(&2:real) pow 64`;;
let mont_b_conc = `&18446744073709551616`;;
let mont_val w = mk_comb(r_of_num_tm, mk_comb(val_tm, w));;
let mont_bit b = mk_comb(r_of_num_tm, mk_comb(bitval_tm, b));;
let mont_word s = mk_var(s,`:int64`);;
let mont_bool s = mk_var(s,`:bool`);;
let mont_num s = mk_var(s,`:num`);;
let mont_real s = mk_var(s,`:real`);;

let mk_radd a b = mk_binop r_add_tm a b;;
let mk_rsub a b = mk_binop r_sub_tm a b;;
let mk_rmul a b = mk_binop r_mul_tm a b;;
let mk_rpow a n = mk_binop r_pow_tm a n;;
let mk_nadd a b = mk_binop num_add_tm a b;;
let mk_nsub a b = mk_binop num_sub_tm a b;;
let mk_nmul a b = mk_binop num_mul_tm a b;;
let mk_nlt a b = mk_binop num_lt_tm a b;;
let mk_rlt a b = mk_binop r_lt_tm a b;;
let mk_rle a b = mk_binop r_le_tm a b;;
let mk_mul_lhs hi lo = mk_radd (mk_rmul mont_b (mont_val hi)) (mont_val lo);;
let mk_acc_lhs pos k =
  let c = mont_bool ("carry_s" ^ string_of_int k) in
  let s = mont_word ("sum_s" ^ string_of_int k) in
  let bterm = if pos then mont_b else mk_comb(r_neg_tm, mont_b) in
  mk_radd (mk_rmul bterm (mont_bit c)) (mont_val s);;

let canon s =
  let b = Buffer.create (String.length s) in
  let sp = ref true in
  String.iter
    (fun c ->
      if c = ' ' || c = '\n' || c = '\t' || c = '\r' then
        (if not !sp then Buffer.add_char b ' '; sp := true)
      else (Buffer.add_char b c; sp := false))
    s;
  Buffer.contents b;;

let md5 s = Digest.to_hex (Digest.string s);;

(* ------------------------------------------------------------------------- *)
(* SHA-256 (FIPS 180-4), lowercase hex.                                      *)
(*                                                                           *)
(* HOL Light's stdlib only offers `Digest` (MD5).  The Rust adjudicator      *)
(* checks SHA-256, so the structured line must carry the same digest.  This  *)
(* is self-contained: no external process, no non-stdlib library.            *)
(* ------------------------------------------------------------------------- *)

let sha256_hex (message : string) =
  let k = [|
    0x428a2f98l; 0x71374491l; 0xb5c0fbcfl; 0xe9b5dba5l;
    0x3956c25bl; 0x59f111f1l; 0x923f82a4l; 0xab1c5ed5l;
    0xd807aa98l; 0x12835b01l; 0x243185bel; 0x550c7dc3l;
    0x72be5d74l; 0x80deb1fel; 0x9bdc06a7l; 0xc19bf174l;
    0xe49b69c1l; 0xefbe4786l; 0x0fc19dc6l; 0x240ca1ccl;
    0x2de92c6fl; 0x4a7484aal; 0x5cb0a9dcl; 0x76f988dal;
    0x983e5152l; 0xa831c66dl; 0xb00327c8l; 0xbf597fc7l;
    0xc6e00bf3l; 0xd5a79147l; 0x06ca6351l; 0x14292967l;
    0x27b70a85l; 0x2e1b2138l; 0x4d2c6dfcl; 0x53380d13l;
    0x650a7354l; 0x766a0abbl; 0x81c2c92el; 0x92722c85l;
    0xa2bfe8a1l; 0xa81a664bl; 0xc24b8b70l; 0xc76c51a3l;
    0xd192e819l; 0xd6990624l; 0xf40e3585l; 0x106aa070l;
    0x19a4c116l; 0x1e376c08l; 0x2748774cl; 0x34b0bcb5l;
    0x391c0cb3l; 0x4ed8aa4al; 0x5b9cca4fl; 0x682e6ff3l;
    0x748f82eel; 0x78a5636fl; 0x84c87814l; 0x8cc70208l;
    0x90befffal; 0xa4506cebl; 0xbef9a3f7l; 0xc67178f2l |] in
  let rotr x n =
    Int32.logor (Int32.shift_right_logical x n) (Int32.shift_left x (32 - n)) in
  let get32 s i =
    let b j = Int32.of_int (Char.code s.[i + j]) in
    Int32.logor (Int32.shift_left (b 0) 24)
      (Int32.logor (Int32.shift_left (b 1) 16)
        (Int32.logor (Int32.shift_left (b 2) 8) (b 3))) in
  let len = String.length message in
  let padded = Buffer.create (len + 72) in
  Buffer.add_string padded message;
  Buffer.add_char padded '\x80';
  let pad = if len mod 64 < 56 then 56 - len mod 64 else 120 - len mod 64 in
  for _ = 1 to pad - 1 do Buffer.add_char padded '\x00' done;
  let bitlen = Int64.mul (Int64.of_int len) 8L in
  for i = 7 downto 0 do
    Buffer.add_char padded
      (Char.chr
         (Int64.to_int
            (Int64.logand (Int64.shift_right_logical bitlen (8 * i)) 0xffL)))
  done;
  let data = Buffer.contents padded in
  let h0 = ref 0x6a09e667l and h1 = ref 0xbb67ae85l
  and h2 = ref 0x3c6ef372l and h3 = ref 0xa54ff53al
  and h4 = ref 0x510e527fl and h5 = ref 0x9b05688cl
  and h6 = ref 0x1f83d9abl and h7 = ref 0x5be0cd19l in
  let w = Array.make 64 0l in
  let blocks = String.length data / 64 in
  for block = 0 to blocks - 1 do
    let base = block * 64 in
    for i = 0 to 15 do w.(i) <- get32 data (base + (i * 4)) done;
    for i = 16 to 63 do
      let s0 = Int32.logxor (rotr w.(i - 15) 7)
                 (Int32.logxor (rotr w.(i - 15) 18)
                    (Int32.shift_right_logical w.(i - 15) 3)) in
      let s1 = Int32.logxor (rotr w.(i - 2) 17)
                 (Int32.logxor (rotr w.(i - 2) 19)
                    (Int32.shift_right_logical w.(i - 2) 10)) in
      w.(i) <- Int32.add (Int32.add w.(i - 16) s0) (Int32.add w.(i - 7) s1)
    done;
    let a = ref !h0 and b = ref !h1 and c = ref !h2 and d = ref !h3
    and e = ref !h4 and f = ref !h5 and g = ref !h6 and h = ref !h7 in
    for i = 0 to 63 do
      let s1 = Int32.logxor (rotr !e 6)
                 (Int32.logxor (rotr !e 11) (rotr !e 25)) in
      let ch = Int32.logxor (Int32.logand !e !f)
                 (Int32.logand (Int32.lognot !e) !g) in
      let t1 = Int32.add (Int32.add (Int32.add !h s1)
                            (Int32.add ch k.(i))) w.(i) in
      let s0 = Int32.logxor (rotr !a 2)
                 (Int32.logxor (rotr !a 13) (rotr !a 22)) in
      let maj = Int32.logxor (Int32.logand !a !b)
                  (Int32.logxor (Int32.logand !a !c) (Int32.logand !b !c)) in
      let t2 = Int32.add s0 maj in
      h := !g; g := !f; f := !e;
      e := Int32.add !d t1;
      d := !c; c := !b; b := !a;
      a := Int32.add t1 t2
    done;
    h0 := Int32.add !h0 !a; h1 := Int32.add !h1 !b;
    h2 := Int32.add !h2 !c; h3 := Int32.add !h3 !d;
    h4 := Int32.add !h4 !e; h5 := Int32.add !h5 !f;
    h6 := Int32.add !h6 !g; h7 := Int32.add !h7 !h
  done;
  String.concat ""
    (List.map (fun x -> Printf.sprintf "%08lx" x)
       [!h0; !h1; !h2; !h3; !h4; !h5; !h6; !h7]);;

(* Read a file's bytes (binary).  Used to hash the ELF the setup asserted the  *)
(* machine code from, inside this process.                                    *)
let read_binary_file path =
  let ic = open_in_bin path in
  let n = in_channel_length ic in
  let s = really_input_string ic n in
  close_in ic;
  s;;

let tekmerion_preloaded_image_marker = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";;
let mont_help_image_sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";;
let mont_help_image_path = "/tmp/img.bin";;

let mont_help_image_bytes_internal =
  let bytes = read_binary_file mont_help_image_path in
  let got = sha256_hex bytes in
  if got <> mont_help_image_sha256 then
    failwith ("mont_help image digest mismatch: got=" ^ got ^ " expected=" ^ mont_help_image_sha256);
  bytes;;

let mont_help_entries_internal : (string * thm) list =
  Marshal.from_string mont_help_image_bytes_internal 0;;

let () =
  let expected = 118 in
  let n = List.length mont_help_entries_internal in
  if n <> expected then
    failwith ("mont_help image theorem count mismatch: " ^ string_of_int n ^ " expected " ^ string_of_int expected);
  let names = List.map fst mont_help_entries_internal in
  if List.length (List.sort_uniq compare names) <> n then
    failwith "mont_help image contains duplicate theorem names";
  List.iter (fun (name, th) ->
    List.iter (fun id ->
      if id < 1 || id > 3 then
        failwith ("mont_help image theorem " ^ name ^ " carries unexpected axiom id " ^ string_of_int id))
      (stamp_of th)) mont_help_entries_internal;;

let mont_help_assoc_internal name =
  match List.assoc_opt name mont_help_entries_internal with
  | Some th -> th
  | None -> failwith ("mont_help image missing theorem: " ^ name);;

let DEV_B64_EQ : thm = mont_help_assoc_internal "DEV_B64_EQ";;
let VAL_POS_REAL : thm = mont_help_assoc_internal "VAL_POS_REAL";;
let VAL_LE_REAL : thm = mont_help_assoc_internal "VAL_LE_REAL";;
let VAL_LT_B_REAL : thm = mont_help_assoc_internal "VAL_LT_B_REAL";;
let PROD_LE_REAL : thm = mont_help_assoc_internal "PROD_LE_REAL";;
let VAL_PROD_LE_REAL : thm = mont_help_assoc_internal "VAL_PROD_LE_REAL";;
let BITVAL_POS_REAL : thm = mont_help_assoc_internal "BITVAL_POS_REAL";;
let BITVAL_LE1_REAL : thm = mont_help_assoc_internal "BITVAL_LE1_REAL";;
let BITVAL_ZERO_LT1 : thm = mont_help_assoc_internal "BITVAL_ZERO_LT1";;
let BITVAL_NOT_REAL : thm = mont_help_assoc_internal "BITVAL_NOT_REAL";;
let BOUNDARY_ZERO : thm = mont_help_assoc_internal "BOUNDARY_ZERO";;
let WORD_VAL_BITVAL : thm = mont_help_assoc_internal "WORD_VAL_BITVAL";;
let WORD_VAL_BITVAL0 : thm = mont_help_assoc_internal "WORD_VAL_BITVAL0";;
let MONT_PIN_MOD : thm = mont_help_assoc_internal "MONT_PIN_MOD";;
let MONT_PIN : thm = mont_help_assoc_internal "MONT_PIN";;
let MONT_SUB_ZERO : thm = mont_help_assoc_internal "MONT_SUB_ZERO";;
let DEV_LT_SUC : thm = mont_help_assoc_internal "DEV_LT_SUC";;
let DEV_LT_SUC_IMP : thm = mont_help_assoc_internal "DEV_LT_SUC_IMP";;
let DEV_NUMSEG_LT_POS : thm = mont_help_assoc_internal "DEV_NUMSEG_LT_POS";;
let DEV_RPOW_SUC_R : thm = mont_help_assoc_internal "DEV_RPOW_SUC_R";;
let DEV_R_ADD_STEP : thm = mont_help_assoc_internal "DEV_R_ADD_STEP";;
let DEV_R_ADD_STEP2 : thm = mont_help_assoc_internal "DEV_R_ADD_STEP2";;
let DEV_WC_TEL_LT_R : thm = mont_help_assoc_internal "DEV_WC_TEL_LT_R";;
let DEV_WC_TEL_N_R : thm = mont_help_assoc_internal "DEV_WC_TEL_N_R";;
let DEV_WC_TEL_LT_R_ALT : thm = mont_help_assoc_internal "DEV_WC_TEL_LT_R_ALT";;
let DEV_WC_TEL_N_R_ALT : thm = mont_help_assoc_internal "DEV_WC_TEL_N_R_ALT";;
let BOR_STEP : thm = mont_help_assoc_internal "BOR_STEP";;
let DEV_BOR_TEL_LT_R_ALT : thm = mont_help_assoc_internal "DEV_BOR_TEL_LT_R_ALT";;
let DEV_BOR_TEL_N_R_ALT : thm = mont_help_assoc_internal "DEV_BOR_TEL_N_R_ALT";;
let MONT_CELL_CARRY_ZERO : thm = mont_help_assoc_internal "MONT_CELL_CARRY_ZERO";;
let MONT_CARRY_ZERO_LT : thm = mont_help_assoc_internal "MONT_CARRY_ZERO_LT";;
let MONT_TOP_BORROW_ZERO : thm = mont_help_assoc_internal "MONT_TOP_BORROW_ZERO";;
let MONT_SUB_ZERO2 : thm = mont_help_assoc_internal "MONT_SUB_ZERO2";;
let MONT_FOLD_EQ : thm = mont_help_assoc_internal "MONT_FOLD_EQ";;
let MONT_ZERO_BOUND : thm = mont_help_assoc_internal "MONT_ZERO_BOUND";;
let PINMOD : thm = mont_help_assoc_internal "PINMOD";;
let REAL_SUB_B1 : thm = mont_help_assoc_internal "REAL_SUB_B1";;
let R_SUB_0_1 : thm = mont_help_assoc_internal "R_SUB_0_1";;
let R_NEG_B_ZERO : thm = mont_help_assoc_internal "R_NEG_B_ZERO";;
let R_NEG_B_M1 : thm = mont_help_assoc_internal "R_NEG_B_M1";;
let VAL_WORD_SUB_01 : thm = mont_help_assoc_internal "VAL_WORD_SUB_01";;
let MONT_SELECT_VAL : thm = mont_help_assoc_internal "MONT_SELECT_VAL";;
let MONT_MASK_EQ : thm = mont_help_assoc_internal "MONT_MASK_EQ";;
let MONT_COND_OR : thm = mont_help_assoc_internal "MONT_COND_OR";;
let WORD_NE_01 : thm = mont_help_assoc_internal "WORD_NE_01";;
let MONT_SELECT_SUM : thm = mont_help_assoc_internal "MONT_SELECT_SUM";;
let MONT_TEL_ADD : thm = mont_help_assoc_internal "MONT_TEL_ADD";;
let MONT_TEL_PROD : thm = mont_help_assoc_internal "MONT_TEL_PROD";;
let MONT_EQ_TO_MONT : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT";;
let MONT_T_LT_2P : thm = mont_help_assoc_internal "MONT_T_LT_2P";;
let MONT_SELECT_MOD : thm = mont_help_assoc_internal "MONT_SELECT_MOD";;
let MONT_CONG_CANCEL : thm = mont_help_assoc_internal "MONT_CONG_CANCEL";;
let MONT_CORRECTION_N4 : thm = mont_help_assoc_internal "MONT_CORRECTION_N4";;
let SUM4_WORDLIST : thm = mont_help_assoc_internal "SUM4_WORDLIST";;
let VAL_LT_B_NUM : thm = mont_help_assoc_internal "VAL_LT_B_NUM";;
let SUM4_WORD_LT_R : thm = mont_help_assoc_internal "SUM4_WORD_LT_R";;
let MONT_CELL_REAL_NUM : thm = mont_help_assoc_internal "MONT_CELL_REAL_NUM";;
let MONT_ADD_C_REAL_NUM : thm = mont_help_assoc_internal "MONT_ADD_C_REAL_NUM";;
let MONT_ADD_B_REAL_NUM : thm = mont_help_assoc_internal "MONT_ADD_B_REAL_NUM";;
let MONT_NOT_IFF_F : thm = mont_help_assoc_internal "MONT_NOT_IFF_F";;
let MONT_COND_SPEC : thm = mont_help_assoc_internal "MONT_COND_SPEC";;
let MONT_WSUM4_R : thm = mont_help_assoc_internal "MONT_WSUM4_R";;
let MONT_TV_REASSOC : thm = mont_help_assoc_internal "MONT_TV_REASSOC";;
let WORD_EQ_01 : thm = mont_help_assoc_internal "WORD_EQ_01";;
let WORD_EQ_11 : thm = mont_help_assoc_internal "WORD_EQ_11";;
let MONT_SELECT_COND_IMP : thm = mont_help_assoc_internal "MONT_SELECT_COND_IMP";;
let MONT_CELL_REAL_NUM_GEN : thm = mont_help_assoc_internal "MONT_CELL_REAL_NUM_GEN";;
let MONT_ADD_C_REAL_NUM_GEN : thm = mont_help_assoc_internal "MONT_ADD_C_REAL_NUM_GEN";;
let WEIGHTED_WORDLIST_N5 : thm = mont_help_assoc_internal "WEIGHTED_WORDLIST_N5";;
let SUM_WORD_LT_R_N5 : thm = mont_help_assoc_internal "SUM_WORD_LT_R_N5";;
let MONT_SELECT_SUM_N5 : thm = mont_help_assoc_internal "MONT_SELECT_SUM_N5";;
let MONT_TEL_ADD_N5 : thm = mont_help_assoc_internal "MONT_TEL_ADD_N5";;
let MONT_TEL_PROD_N5 : thm = mont_help_assoc_internal "MONT_TEL_PROD_N5";;
let MONT_EQ_TO_MONT_N5 : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT_N5";;
let MONT_T_LT_2P_N5 : thm = mont_help_assoc_internal "MONT_T_LT_2P_N5";;
let MONT_SELECT_MOD_N5 : thm = mont_help_assoc_internal "MONT_SELECT_MOD_N5";;
let MONT_CORRECTION_N5 : thm = mont_help_assoc_internal "MONT_CORRECTION_N5";;
let MONT_TV_REASSOC_N5 : thm = mont_help_assoc_internal "MONT_TV_REASSOC_N5";;
let WEIGHTED_WORDLIST_N6 : thm = mont_help_assoc_internal "WEIGHTED_WORDLIST_N6";;
let SUM_WORD_LT_R_N6 : thm = mont_help_assoc_internal "SUM_WORD_LT_R_N6";;
let MONT_SELECT_SUM_N6 : thm = mont_help_assoc_internal "MONT_SELECT_SUM_N6";;
let MONT_TEL_ADD_N6 : thm = mont_help_assoc_internal "MONT_TEL_ADD_N6";;
let MONT_TEL_PROD_N6 : thm = mont_help_assoc_internal "MONT_TEL_PROD_N6";;
let MONT_EQ_TO_MONT_N6 : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT_N6";;
let MONT_T_LT_2P_N6 : thm = mont_help_assoc_internal "MONT_T_LT_2P_N6";;
let MONT_SELECT_MOD_N6 : thm = mont_help_assoc_internal "MONT_SELECT_MOD_N6";;
let MONT_CORRECTION_N6 : thm = mont_help_assoc_internal "MONT_CORRECTION_N6";;
let MONT_TV_REASSOC_N6 : thm = mont_help_assoc_internal "MONT_TV_REASSOC_N6";;
let WEIGHTED_WORDLIST_N7 : thm = mont_help_assoc_internal "WEIGHTED_WORDLIST_N7";;
let SUM_WORD_LT_R_N7 : thm = mont_help_assoc_internal "SUM_WORD_LT_R_N7";;
let MONT_SELECT_SUM_N7 : thm = mont_help_assoc_internal "MONT_SELECT_SUM_N7";;
let MONT_TEL_ADD_N7 : thm = mont_help_assoc_internal "MONT_TEL_ADD_N7";;
let MONT_TEL_PROD_N7 : thm = mont_help_assoc_internal "MONT_TEL_PROD_N7";;
let MONT_EQ_TO_MONT_N7 : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT_N7";;
let MONT_T_LT_2P_N7 : thm = mont_help_assoc_internal "MONT_T_LT_2P_N7";;
let MONT_SELECT_MOD_N7 : thm = mont_help_assoc_internal "MONT_SELECT_MOD_N7";;
let MONT_CORRECTION_N7 : thm = mont_help_assoc_internal "MONT_CORRECTION_N7";;
let MONT_TV_REASSOC_N7 : thm = mont_help_assoc_internal "MONT_TV_REASSOC_N7";;
let WEIGHTED_WORDLIST_N8 : thm = mont_help_assoc_internal "WEIGHTED_WORDLIST_N8";;
let SUM_WORD_LT_R_N8 : thm = mont_help_assoc_internal "SUM_WORD_LT_R_N8";;
let MONT_SELECT_SUM_N8 : thm = mont_help_assoc_internal "MONT_SELECT_SUM_N8";;
let MONT_TEL_ADD_N8 : thm = mont_help_assoc_internal "MONT_TEL_ADD_N8";;
let MONT_TEL_PROD_N8 : thm = mont_help_assoc_internal "MONT_TEL_PROD_N8";;
let MONT_EQ_TO_MONT_N8 : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT_N8";;
let MONT_T_LT_2P_N8 : thm = mont_help_assoc_internal "MONT_T_LT_2P_N8";;
let MONT_SELECT_MOD_N8 : thm = mont_help_assoc_internal "MONT_SELECT_MOD_N8";;
let MONT_CORRECTION_N8 : thm = mont_help_assoc_internal "MONT_CORRECTION_N8";;
let MONT_TV_REASSOC_N8 : thm = mont_help_assoc_internal "MONT_TV_REASSOC_N8";;
let WEIGHTED_WORDLIST_N9 : thm = mont_help_assoc_internal "WEIGHTED_WORDLIST_N9";;
let SUM_WORD_LT_R_N9 : thm = mont_help_assoc_internal "SUM_WORD_LT_R_N9";;
let MONT_SELECT_SUM_N9 : thm = mont_help_assoc_internal "MONT_SELECT_SUM_N9";;
let MONT_TEL_ADD_N9 : thm = mont_help_assoc_internal "MONT_TEL_ADD_N9";;
let MONT_TEL_PROD_N9 : thm = mont_help_assoc_internal "MONT_TEL_PROD_N9";;
let MONT_EQ_TO_MONT_N9 : thm = mont_help_assoc_internal "MONT_EQ_TO_MONT_N9";;
let MONT_T_LT_2P_N9 : thm = mont_help_assoc_internal "MONT_T_LT_2P_N9";;
let MONT_SELECT_MOD_N9 : thm = mont_help_assoc_internal "MONT_SELECT_MOD_N9";;
let MONT_CORRECTION_N9 : thm = mont_help_assoc_internal "MONT_CORRECTION_N9";;
let MONT_TV_REASSOC_N9 : thm = mont_help_assoc_internal "MONT_TV_REASSOC_N9";;
