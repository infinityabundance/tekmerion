open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_mul_4_8_mc = define_from_elf "bignum_mul_4_8_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/fastmul/bignum_mul_4_8.o";;
let BIGNUM_MUL_4_8_EXEC = ARM_MK_EXEC_RULE bignum_mul_4_8_mc;;

let out = stdout;;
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

let is_space_char c = c = ' ' || c = '\n' || c = '\t' || c = '\r';;

(* Read the double-quoted string at or after index [i]; returns                *)
(* [Some (contents, next_index)] or [None].                                    *)
let quoted_string_at s i =
  let n = String.length s in
  let rec skip j = if j < n && is_space_char s.[j] then skip (j + 1) else j in
  let j = skip i in
  if j >= n || s.[j] <> '"' then None
  else
    let b = Buffer.create 32 in
    let rec go k =
      if k >= n then None
      else if s.[k] = '"' then Some (Buffer.contents b, k + 1)
      else (Buffer.add_char b s.[k]; go (k + 1))
    in
    go (j + 1);;

(* All (constant, elf path) pairs from `define_assert_from_elf "c" "path"`.    *)
let asserted_object_pairs text =
  let needle = "define_assert_from_elf" in
  let nl = String.length needle in
  let n = String.length text in
  let rec scan i acc =
    if i + nl > n then List.rev acc
    else if String.sub text i nl = needle then
      match quoted_string_at text (i + nl) with
      | Some (name, j) ->
          (match quoted_string_at text j with
           | Some (path, _) -> scan (i + nl) ((name, path) :: acc)
           | None -> scan (i + nl) acc)
      | None -> scan (i + nl) acc
    else scan (i + 1) acc
  in
  scan 0 [];;

let occurs_substring needle haystack =
  let nl = String.length needle in
  let nh = String.length haystack in
  let rec go i =
    if i + nl > nh then false
    else if String.sub haystack i nl = needle then true
    else go (i + 1)
  in
  nl > 0 && go 0;;

(* The ELF path the kernel asserted the machine code from.  The path comes     *)
(* from the benchmark setup text (the same `define_assert_from_elf` call the   *)
(* kernel executed), selected by the machine-code constant the goal names.    *)
(* [None] means the choice is unavailable or ambiguous; the verdict is then   *)
(* `unbound`, never `checked`.                                                *)
let asserted_object_path goal_text =
  match Sys.getenv_opt "TEKMERION_CAPTURE_SETUP" with
  | None -> None
  | Some setup ->
      (try
         let pairs = asserted_object_pairs (read_binary_file setup) in
         let named =
           List.filter (fun (name, _) -> occurs_substring name goal_text) pairs
         in
         (match named with
          | [ (_, path) ] -> Some path
          | _ ->
              (match pairs with
               | [ (_, path) ] -> Some path
               | _ -> None))
       with _ -> None);;

(* SHA-256 of the ELF bytes on disk, computed in this process. *)
let object_sha256 goal =
  match asserted_object_path (canon (string_of_term goal)) with
  | None -> None
  | Some path ->
      (try Some (sha256_hex (read_binary_file path)) with _ -> None);;

let dump_goals tag gl =
  Printf.fprintf out "BEGIN %s COUNT %d\n" tag (List.length gl);
  List.iteri
    (fun i (asl,w) ->
      Printf.fprintf out "GOAL %d ASMS %d\n" i (List.length asl);
      List.iter
        (fun (_,th) -> Printf.fprintf out "ASM %s\n" (canon (string_of_term (concl th))))
        asl;
      let ts = canon (string_of_term w) in
      Printf.fprintf out "CONCL %s\n" ts;
      let asmtext =
        List.fold_left (fun a (_,th) -> a ^ "\n" ^ canon (string_of_term (concl th)))
          "" asl in
      Printf.fprintf out "DIGEST %s\n" (md5 (asmtext ^ "\n==>\n" ^ ts)))
    gl;
  Printf.fprintf out "END %s\n" tag;
  flush out;;

let run_capture tag tm tac =
  set_goal([],tm);
  e tac;
  let (_,gs,_) = hd(!current_goalstack) in
  dump_goals tag gs;;

(* The foundational axiom mask the project accepts: ETA_AX, SELECT_AX and   *)
(* INFINITY_AX are the three basic axioms, numbered 1..3.  Any other axiom    *)
(* used by the derivation is given an id from 4 upward, so the mask is not    *)
(* silently truncated to the foundational three.                              *)
(* The mask is the theorem's own per-axiom stamp from the stamp3 kernel         *)
(* (`stamp_of th`), not the session-wide registry.  The three basic axioms are  *)
(* allocated ids 1..3 by construction; any other axiom the derivation touches  *)
(* gets an id >= 4, so the mask cannot silently truncate to the foundational    *)
(* set.                                                                        *)
let axiom_mask th = stamp_of th;;

(* Emit the structured verdict for a proved theorem.  The counts, the mask and  *)
(* the conclusion hash are read from `th`.  A HOL Light `thm` is anonymous    *)
(* (`Sequent(hyps, concl)`), so the name is the proof-site binding; it is      *)
(* accepted only when the object's conclusion is the goal registered for that   *)
(* binding, and the authority is the hash computed from the object, not the    *)
(* string.                                                                    *)
let report_structured name goal th =
  if concl th <> goal then
    Printf.fprintf out
      "===VERDICT=== status=unbound theorem=%s reason=conclusion-does-not-match-goal\n"
      name
  else begin
    let conclusion = canon (string_of_term (concl th)) in
    let mask = axiom_mask th in
    match object_sha256 goal with
    | None ->
        Printf.fprintf out
          "===VERDICT=== status=unbound theorem=%s reason=object-unknown\n"
          name
    | Some obj ->
        Printf.fprintf out
          "===VERDICT=== status=checked theorem=%s conclusion_sha256=%s hyp=%d frees=%d axiom_mask=%s object_sha256=%s\n"
          name (sha256_hex conclusion) (List.length (hyp th))
          (List.length (frees (concl th)))
          (String.concat "," (List.map string_of_int mask)) obj
  end;
  flush out;;


let capture_goal : term =
`!z x y a b pc.
      nonoverlapping (word pc,0x224) (z,8 * 8)
      ==> ensures arm
            (\s. aligned_bytes_loaded s (word pc) bignum_mul_4_8_mc /\
                 read PC s = word pc /\
                 C_ARGUMENTS [z; x; y] s /\
                 bignum_from_memory (x,4) s = a /\
                 bignum_from_memory (y,4) s = b)
            (\s. read PC s = word (pc + 0x220) /\
                 bignum_from_memory (z,8) s = a * b)
            (MAYCHANGE [PC; X1; X2; X3; X4; X5; X6; X7; X8; X9; X10; X11;
                        X12; X13; X14; X15; X16; X17] ,,
             MAYCHANGE [memory :> bytes(z,8 * 8)] ,,
             MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
let TEKMERION_MEASURE = ref false
in
let TEKMERION_INF : (unit -> int) ref = ref (fun () -> 0)
in
(* ========================================================================= *)
(* TEKMERION-OWNED ARM simulation tactic (XXX.G3).                           *)
(*                                                                           *)
(* NOT part of the shared s2n-bignum framework.  Inlined only into generated *)
(* Tekmerion answers; the upstream `ARM_ACCSTEPS_TAC`, `ARM_STEP_TAC` and    *)
(* `ASSUMPTION_STATE_UPDATE_TAC` are untouched.  The step body is a copy of  *)
(* `arm/proofs/arm.ml:ARM_STEP_TAC` with two substitutions: the assumption   *)
(* update skips a hypothesis about a component this step overwrites, and it   *)
(* drops a hypothesis once every state component it reads is past its last    *)
(* use in the decoded instruction sequence (XXXI.A/E).  The liveness analysis *)
(* is computed once per proof from the exec rule's `decode_ths` array and is  *)
(* conservative: it records a superset of the true reads, so it never drops a *)
(* fact whose component is read later.  Intermediate assumption sets differ   *)
(* from the upstream backend; the final theorem and bridge hypotheses are     *)
(* aconv-identical.  See research/receipts/xxx-state-propagation-feasibility. *)
(* ========================================================================= *)

(* `TRY` under another name.  The offline OCaml parse gate lower-cases HOL   *)
(* value names but must keep `TRY` (its lower-case spelling is a keyword); an *)
(* upper-case value then cannot be an operand of `o` in stock OCaml syntax.  *)
(* This alias has the same value and a name the gate can lower, so the        *)
(* framework expression below is copied verbatim from arm.ml.                *)
let TEKMERION_TRY = TRY
in
(* The write spine of the step: `write c1 y1 (... (write cn yn s))`. *)
let TEKMERION_WRITTEN_COMPONENTS uth =
  let rec go acc tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),c),_),t) -> go (c::acc) t
    | _ -> acc in
  go [] (lhand(concl uth))
in
(* The components `c` with a subterm `read c s` in `tm`. *)
let TEKMERION_READS_OF_STATE s tm =
  let rec go acc tm =
    match tm with
      Comb(a,b) ->
        let acc' =
          (match tm with
             Comb(Comb(Const("read",_),c),st) when aconv st s -> c::acc
           | _ -> acc) in
        go (go acc' a) b
    | Abs(_,b) -> go acc b
    | _ -> acc in
  go [] tm
in
(* ------------------------------------------------------------------------- *)
(* XXXI.A: one static read/write/last-use analysis per proof.                *)
(*                                                                           *)
(* The decoded instruction sequence is available, once per proof, as the      *)
(* exec rule's `decode_ths` array: entry i is the `arm_decode` theorem for    *)
(* byte offset i, whose conclusion names the concrete instruction term.       *)
(* From those terms this computes, once (cached on the array's identity),     *)
(* a component key -> last simulated step at which some instruction can read  *)
(* it, and the first store step.  It is a *conservative* analysis: a key is    *)
(* recorded as read by every instruction whose decoded term mentions the       *)
(* component (source or destination), every instruction is treated as reading *)
(* all four flags and PC (the fetch), and a load is treated as reading the     *)
(* 8-byte words at its immediate offset (or all memory if its offset is not   *)
(* an immediate).  A superset of the true reads can only keep an assumption   *)
(* longer; it can never drop a live one.                                      *)
(*                                                                           *)
(* Memory is keyed by the immediate byte offset (`mem:<off>`), extracted from *)
(* the assumptions' `word_add base (word off)` address and from the load's    *)
(* immediate.  Input-array facts therefore die after the load that consumes   *)
(* them rather than after the last load of any address.  From the first store *)
(* step onward memory liveness is disabled: store-produced facts must survive *)
(* to the final proof and are only ever removed by the supersede rule.        *)
(* ------------------------------------------------------------------------- *)

let TEKMERION_NUMERAL_VALUE tm =
  let rec go t =
    match t with
      Comb(Const("word",_),n) -> go n
    | Comb(Const("iword",_),n) -> go n
    | Comb(Const("int_of_num",_),n) -> go n
    | Comb(Const("NUMERAL",_),n) -> go n
    | Comb(Const("BIT0",_),n) -> 2 * go n
    | Comb(Const("BIT1",_),n) -> 2 * go n + 1
    | Const("_0",_) -> 0
    | _ -> dest_small_numeral t in
  try Some(go tm) with _ -> None
in
let TEKMERION_REG_INDEX name =
  let n = String.length name in
  if n >= 2 && (name.[0] = 'X' || name.[0] = 'W') then
    (try Some(int_of_string(String.sub name 1 (n - 1))) with _ -> None)
  else None
in
let TEKMERION_HAS_CONST name tm =
  let rec go t =
    match t with
      Const(n,_) -> (n = name)
    | Comb(a,b) -> go a || go b
    | Abs(_,b) -> go b
    | _ -> false in
  go tm
in
let TEKMERION_HEAD_NAME tm =
  let rec h t = match t with Comb(a,_) -> h a | Const(n,_) -> n | _ -> "" in
  let n = h tm in
  if String.length n > 4 && String.sub n 0 4 = "arm_"
  then String.sub n 4 (String.length n - 4) else n
in
let TEKMERION_IS_LOAD h =
  (String.length h >= 2 && String.sub h 0 2 = "LD") ||
  List.mem h ["SWP";"SWPA";"SWPAL";"SWPL";
              "CAS";"CASA";"CASAL";"CASL"]
in
let TEKMERION_IS_STORE h =
  (String.length h >= 2 && String.sub h 0 2 = "ST") ||
  List.mem h ["SWP";"SWPA";"SWPAL";"SWPL";
              "CAS";"CASA";"CASAL";"CASL"]
in
(* Branches and returns.  The liveness filter is only valid on straight-line
   code; a branch anywhere disables it (the old, correct behaviour).  A
   single-entry straight-line body may end in `ret`, so a *trailing* return is
   allowed: `CFI_RET` expands to `ret` in every s2n-bignum routine. *)
let TEKMERION_IS_CONTROL_FLOW h =
  List.mem h ["B";"BL";"BR";"BLR";"RET";"CBZ";"CBNZ";"TBZ";"TBNZ";"BC";
              "BRAA";"BRAAZ";"BRAB";"BRABZ";"BLRAA";"BLRAAZ";"BLRAB";"BLRABZ";
              "ERET";"RETAA";"RETAB"] ||
  (String.length h >= 2 && String.sub h 0 2 = "B.")
in
let TEKMERION_IS_RETURN h =
  List.mem h ["RET";"RETAA";"RETAB";"ERET"]
in
(* Distinct numerals that appear as `word n` / `iword (&n)`.  A word literal is
   consumed whole: its internal numeral representation must not be rescanned. *)
let TEKMERION_DISTINCT_NUMERALS tm =
  let rec go acc t =
    match t with
      Comb(Const("word",_),_) | Comb(Const("iword",_),_) ->
        (match TEKMERION_NUMERAL_VALUE t with
           Some v -> if List.mem v acc then acc else v::acc
         | None -> acc)
    | Const("_0",_) -> if List.mem 0 acc then acc else 0::acc
    | Comb(a,b) -> go (go acc a) b
    | Abs(_,b) -> go acc b
    | _ -> acc in
  List.sort compare (go [] tm)
in
(* Component key: `reg:<i>`, `flag:<name>`, `mem:<off>`, `PC`, `zero`. *)
let TEKMERION_COMPONENT_KEY tm =
  let h = TEKMERION_HEAD_NAME tm in
  let ctor_reg () =
    if List.mem h ["XREG";"XREG'";"XREG_SP";"WREG";"WREG'";"WREG_SP"] then
      match tm with
        Comb(_,arg) -> (match TEKMERION_NUMERAL_VALUE arg with
                         Some k -> Some("reg:" ^ string_of_int k)
                       | None -> None)
      | _ -> None
    else None in
  let rec find_element t =
    match t with
      Comb(Comb(Const("element",_),_),n) -> TEKMERION_NUMERAL_VALUE n
    | Comb(a,b) -> (match find_element a with
                      Some _ as r -> r
                    | None -> find_element b)
    | Abs(_,b) -> find_element b
    | _ -> None in
  match tm with
    Const(name,_) when name = "PC" -> Some "PC"
  | Const(name,_) when List.mem name ["CF";"ZF";"NF";"VF"] ->
      Some("flag:" ^ name)
  | Const(name,_) when name = "events" -> Some "events"
  | Const(name,_) when name = "SP" -> Some "reg:31"
  | Const(name,_) when name = "XZR" || name = "ZR" || name = "WZR" ->
      Some "zero"
  | Const(name,_) ->
      (match TEKMERION_REG_INDEX name with
         Some k -> Some("reg:" ^ string_of_int k)
       | None -> None)
  | _ ->
      (match ctor_reg() with
         Some _ as r -> r
       | None ->
           if TEKMERION_HAS_CONST "memory" tm then
             (match TEKMERION_DISTINCT_NUMERALS tm with
                [v] -> Some("mem:" ^ string_of_int v)
              | [] -> Some "mem:0"
              | _ -> None)
           else if TEKMERION_HAS_CONST "simdregisters" tm then Some "simd"
           else if TEKMERION_HAS_CONST "flags" tm then Some "flag:any"
           else if TEKMERION_HAS_CONST "registers" tm then
             (match find_element tm with
                Some k -> Some("reg:" ^ string_of_int k)
              | None -> None)
           else None)
in
(* The 8-byte offsets a load reads at immediate offset `off`; None = unknown. *)
let TEKMERION_LOAD_OFFSETS h = function
    None -> None
  | Some off ->
      if h = "LDP" || h = "LDPSW" then Some [off; off + 8]
      else if List.mem h ["LDR";"LDUR";"LDAR";"LDAXR";"LDXR";"LDRSW";
                          "LDRSB";"LDRSH";"LDRB";"LDRH"] then Some [off]
      else None
in
let TEKMERION_FIRST_NUMERAL tm =
  let rec go t =
    match t with
      Comb(Const("iword",_),_) | Comb(Const("word",_),_) ->
        TEKMERION_NUMERAL_VALUE t
    | Comb(a,b) -> (match go a with Some _ as r -> r | None -> go b)
    | Abs(_,b) -> go b
    | _ -> None in
  go tm
in
(* Flags read by a condition code.  AL/NV read none; an unrecognised condition
   is treated as reading all four (conservative). *)
let TEKMERION_CONDITION_FLAGS name =
  match name with
    "Condition_EQ" | "Condition_NE" -> ["flag:ZF"]
  | "Condition_CS" | "Condition_HS" | "Condition_CC" | "Condition_LO" ->
      ["flag:CF"]
  | "Condition_MI" | "Condition_PL" -> ["flag:NF"]
  | "Condition_VS" | "Condition_VC" -> ["flag:VF"]
  | "Condition_HI" | "Condition_LS" -> ["flag:CF";"flag:ZF"]
  | "Condition_GE" | "Condition_LT" -> ["flag:NF";"flag:VF"]
  | "Condition_GT" | "Condition_LE" ->
      ["flag:ZF";"flag:NF";"flag:VF"]
  | "Condition_AL" | "Condition_NV" -> []
  | _ -> ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"]
in
(* Flags an instruction reads: the carry-in of ADC/SBC/ADCK/SBCK/NGC, and the
   flags its condition code consults.  No other ARM instruction reads a flag;
   a condition-consuming mnemonic whose condition is not a recognisable alias
   is treated as reading all four (conservative). *)
let TEKMERION_INSTRUCTION_FLAG_KEYS inst =
  let h = TEKMERION_HEAD_NAME inst in
  let acc = ref [] in
  let add k = if not (List.mem k !acc) then acc := k :: !acc in
  if List.mem h ["ADC";"ADCS";"SBC";"SBCS";"NGC";"NGCS";
                 "ADCK";"ADCSK";"SBCK";"SBCSK"] then add "flag:CF";
  let saw_cond = ref false in
  let rec scan t =
    (match t with
       Const(n,_) when String.length n > 10 &&
                       String.sub n 0 10 = "Condition_" ->
         saw_cond := true;
         List.iter add (TEKMERION_CONDITION_FLAGS n)
     | Const(n,_) when n = "Condition" -> saw_cond := true
     | _ -> ());
    match t with
      Comb(a,b) -> scan a; scan b
    | Abs(_,b) -> scan b
    | _ -> () in
  scan inst;
  if !acc = [] &&
     (!saw_cond ||
      List.mem h ["CSEL";"CSINC";"CSINV";"CSNEG";"CCMP";"CCMN";"B"]) then
    List.iter add ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"];
  !acc
in
(* Flags an instruction definitely writes.  Deliberately an under-approximation:
   a missed write only keeps a fact longer, never drops a live one. *)
let TEKMERION_INSTRUCTION_FLAG_WRITES inst =
  let h = TEKMERION_HEAD_NAME inst in
  if List.mem h ["ADDS";"SUBS";"ADCS";"SBCS";"NEGS";"NEGCS";
                 "ANDS";"BICS";"EORS";"ORRS";"MOVS";"MOVKS";
                 "CMP";"CMN";"TST";"CCMP";"CCMN"] then
    ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"]
  else []
in
(* Conservative read keys of one decoded instruction. *)
let TEKMERION_INSTRUCTION_READ_KEYS inst =
  let rec collect acc t =
    let acc =
      (match TEKMERION_COMPONENT_KEY t with
         Some k when not (String.length k >= 4 && String.sub k 0 4 = "mem:")
                    -> if List.mem k acc then acc else k::acc
       | _ -> acc) in
    match t with
      Comb(a,b) -> collect (collect acc a) b
    | Abs(_,b) -> collect acc b
    | _ -> acc in
  let h = TEKMERION_HEAD_NAME inst in
  let keys = collect [] inst in
  let keys =
    if TEKMERION_IS_LOAD h then
      (match TEKMERION_LOAD_OFFSETS h (TEKMERION_FIRST_NUMERAL inst) with
         Some offs ->
           List.fold_left
             (fun a off -> ("mem:" ^ string_of_int off)::a) keys offs
       | None -> "mem:coarse"::keys)
    else keys in
  List.fold_left (fun a k -> if List.mem k a then a else k::a)
    ("PC"::keys) (TEKMERION_INSTRUCTION_FLAG_KEYS inst)
in
(* Cached (array identity, last_use, flag epoch-dead, first_store, n_instr). *)
let tekmerion_liveness =
  ref (None : (thm option array * (string * int) list *
               (string * int) list * int * int) option)
in
let tekmerion_liveness_disabled_reported = ref false
in
let TEKMERION_LIVENESS decode_ths =
  match !tekmerion_liveness with
    Some(arr,lu,fd,fs,n) when arr == decode_ths -> Some(lu,fd,fs,n)
  | _ ->
      (try
         let instrs =
           Array.fold_right
             (fun d acc ->
                match d with
                  Some th ->
                    let body = snd(strip_forall(concl th)) in
                    rand(snd(dest_imp body)) :: acc
                | None -> acc)
             decode_ths [] in
         let n = List.length instrs in
         if n = 0 then begin
           if !TEKMERION_MEASURE then begin
             Printf.printf "TEKMERION_LIVENESS_UNAVAILABLE empty-decode\n%!";
             Printf.printf "LEVER liveness on=0 reason=empty-decode\n%!"
           end;
           None
         end else begin
           let straight = ref true in
           let lu = ref [] in
           let first_store = ref (n + 1) in
           let freads = ref [] and fwrites = ref [] in
           List.iteri
             (fun i inst ->
                let step = i + 1 in
                let h = TEKMERION_HEAD_NAME inst in
                (* A trailing `ret` is the body's exit, not a control-flow
                   join; anything else that transfers control disables the
                   filter. *)
                if TEKMERION_IS_CONTROL_FLOW h &&
                   not (i = n - 1 && TEKMERION_IS_RETURN h) then
                  straight := false;
                if TEKMERION_IS_STORE h &&
                   !first_store > step then first_store := step;
                List.iter
                  (fun k -> lu := (k,step) :: List.remove_assoc k !lu)
                  (TEKMERION_INSTRUCTION_READ_KEYS inst);
                List.iter
                  (fun k -> freads := (k,step) :: !freads)
                  (TEKMERION_INSTRUCTION_FLAG_KEYS inst);
                List.iter
                  (fun k -> fwrites := (k,step) :: !fwrites)
                  (TEKMERION_INSTRUCTION_FLAG_WRITES inst))
             instrs;
           if not !straight then begin
             if !TEKMERION_MEASURE then begin
               Printf.printf
                 "TEKMERION_LIVENESS_UNAVAILABLE non-straight-line\n%!";
               Printf.printf "LEVER liveness on=0 reason=non-straight-line\n%!"
             end;
             None
           end else begin
           let lu = !lu in
           let fs = !first_store in
           (* Epoch liveness for flags: a fact about flag f, created at the last
              write of f, is dead once no read of f remains before the next write
              of f (the write supersedes it).  Sharper than the global last-read
              and conservative: the write table is an under-approximation. *)
           let flags = ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"] in
           let fdead =
             List.fold_left
               (fun acc f ->
                  let ws = List.sort compare
                    (List.filter_map
                       (fun (k,s) -> if k = f then Some s else None) !fwrites)
                  and rs = List.sort compare
                    (List.filter_map
                       (fun (k,s) -> if k = f then Some s else None) !freads) in
                  let acc = ref acc in
                  for step = 1 to n do
                    let w =
                      try List.find (fun s -> s >= step) ws
                      with Not_found -> n + 1 in
                    let live = List.exists (fun r -> step <= r && r <= w) rs in
                    if not live then acc := (f,step) :: !acc
                  done;
                  !acc)
               [] flags in
           if !TEKMERION_MEASURE then begin
             Printf.printf
               "TEKMERION_LIVENESS instructions=%d first_store=%d last_use=%s flag_dead=%s\n%!"
               n fs
               (String.concat ";"
                  (List.map (fun (k,s) -> k ^ "@" ^ string_of_int s)
                     (List.sort compare lu)))
               (String.concat ";"
                  (List.map (fun (k,s) -> k ^ "@" ^ string_of_int s)
                     (List.sort compare fdead)));
             Printf.printf "LEVER liveness on=1 instructions=%d first_store=%d\n%!"
               n fs
           end;
           tekmerion_liveness := Some(decode_ths,lu,fdead,fs,n);
           Some(lu,fdead,fs,n)
           end
         end
       with e ->
         let msg = Printexc.to_string e in
         if !TEKMERION_MEASURE then begin
           Printf.printf "TEKMERION_LIVENESS_UNAVAILABLE %s\n%!" msg;
           Printf.printf "LEVER liveness on=0 reason=%s\n%!" msg
         end;
         None)
in
(* A fact is dead when every component it reads is dead: a flag by its epoch,
   anything else once it has passed its last use in the decoded sequence.  A
   memory fact is never dropped from the first store step onward, so a
   store-produced fact survives to the final proof (the supersede rule still
   removes the one it overwrites).  An unclassified component, or a fact with
   no state read, is never dropped. *)
let TEKMERION_DEAD_READS step lu fdead first_store rs =
  let is_mem k = String.length k >= 4 && String.sub k 0 4 = "mem:" in
  let is_flag k = String.length k >= 5 && String.sub k 0 5 = "flag:" in
  let key_dead k =
    if is_flag k then List.mem (k,step) fdead
    else if is_mem k && step > first_store then false
    else
      let last = try List.assoc k lu with Not_found -> 0 in
      let last =
        if is_mem k then
          max last (try List.assoc "mem:coarse" lu with Not_found -> 0)
        else last in
      last < step in
  let keys = List.filter_map TEKMERION_COMPONENT_KEY rs in
  (List.length keys = List.length rs) && keys <> [] &&
  List.for_all key_dead keys
in
(* components.ml:ASSUMPTION_STATE_UPDATE_TAC plus the supersede and liveness
   filters (XXXI.A/E). *)
let tekmerion_supersede_fired = ref 0
in
let TEKMERION_ASSUMPTION_STATE_UPDATE_TAC live step =
  let rec memorable tm =
    match tm with
      Var(_,_) -> false
    | Abs(_,b) -> memorable b
    | Const(n,_) -> n = "memory"
    | Comb(s,t) -> memorable s || memorable t in
  fun gl ->
   let inf_before = !TEKMERION_INF () in
   (DISCH_THEN(fun uth ->
   let utm = lhand(concl uth)
   and thl = map snd (fst gl) in
   let s = repeat rand utm in
   let ws = TEKMERION_WRITTEN_COMPONENTS uth in
   let dropped = ref [] in
   let keep thi =
     let rs = TEKMERION_READS_OF_STATE s (concl thi) in
     let sup = exists (fun r -> exists (aconv r) ws) rs in
     let dead =
       match live with
         Some(lu,fd,fs,_) -> not sup && TEKMERION_DEAD_READS step lu fd fs rs
       | None -> false in
     if dead then
       dropped := List.map (fun r -> match TEKMERION_COMPONENT_KEY r with
                                      Some k -> k | None -> "?") rs @ !dropped;
     not sup && not dead in
   let newthms =
     if memorable utm then
       let thy,thn = partition (vfree_in s o concl) thl in
       let cxt = (NONOVERLAPPING_DRIVERS thn,FILTER_CANONIZE_ASSUMPTIONS thn) in
       mapfilter (fun thi -> STATE_UPDATE_RULE cxt uth thi) (filter keep thy)
     else
       let thy = filter (fun thi -> vfree_in s (concl thi) && keep thi) thl in
       mapfilter (fun thi -> STATE_UPDATE_RULE ([],[]) uth thi) thy in
   (if step > 0 && !TEKMERION_MEASURE then begin
      let nd = List.length !dropped in
      Printf.printf "TEKMERION_LIVE step=%d dropped=%d keys=%s\n%!" step nd
        (String.concat "," (List.sort compare !dropped));
      if nd > 0 then begin
        incr tekmerion_supersede_fired;
        Printf.printf "LEVER supersede step=%d dropped=%d delta=%d\n%!" step nd
          (!TEKMERION_INF () - inf_before)
      end
    end);
   MP_TAC uth THEN MAP_EVERY ASSUME_TAC newthms)) gl
in
(* ------------------------------------------------------------------------- *)
(* One-shot MAYCHANGE frame update (XXX.G6).                                  *)
(*                                                                           *)
(* The shipped MAYCHANGE_STATE_UPDATE_TAC extends the frame one write at a   *)
(* time and, for every write, canonicalises the whole accumulated prefix and  *)
(* then commutes the new component back into it.  Measured on the IX.103     *)
(* `neg` answer that is 196,493 inferences for 61 writes, of which ~76,000    *)
(* are spent commuting a component that is not in the frame at all: the       *)
(* commutation is thrown away and the component appended.                    *)
(*                                                                           *)
(* This rule instead reads the step's write spine as a list first (out of     *)
(* band), keeps the frame in canonical ASSIGNS form for the whole step (one   *)
(* canonicalisation of the incoming frame, one of each new entry), decides    *)
(* membership by comparing components instead of by commuting, and converts   *)
(* back to the shipped MAYCHANGE form once at the end of the step.  A         *)
(* component already in the frame costs one move-back (which the shipped      *)
(* rule also pays); a component that is not in it costs only the append.      *)
(* Every step is a kernel proof built from the framework's own rules; the     *)
(* frame term after every step is the term the shipped rule produces.  See   *)
(* research/receipts/xxx-state-propagation-feasibility.md section 3.2.        *)
(* ------------------------------------------------------------------------- *)

(* Components of a frame term, in chain order.  A node is `MAYCHANGE [c]`,   *)
(* `ASSIGNS c`, or the identity `(=)` (the canonical form of MAYCHANGE []).   *)
let TEKMERION_NODE_COMPONENT tm =
  match tm with
    Comb(Const("ASSIGNS",_),c) -> Some c
  | Comb(Const("MAYCHANGE",_),lst) ->
      (match lst with
         Comb(Comb(Const("CONS",_),c),_) -> Some c
       | _ -> None)
  | Const("=",_) -> None
  | _ -> failwith "TEKMERION_NODE_COMPONENT"
in
(* The chain as a list of nodes, for either association. *)
let rec TEKMERION_FRAME_NODES tm =
  match tm with
    Comb(Comb(Const(",,",_),l),r) ->
      TEKMERION_FRAME_NODES l @ TEKMERION_FRAME_NODES r
  | _ -> [tm]
in
let TEKMERION_FRAME_COMPONENTS tm =
  let rec go acc = function
    | [] -> rev acc
    | n::rest ->
        (match TEKMERION_NODE_COMPONENT n with
           Some c -> go (c::acc) rest
         | None -> go acc rest) in
  go [] (TEKMERION_FRAME_NODES tm)
in
(* Component-indexed resolution of the swap lemmas: the framework's own cache *)
(* is keyed on constant components only, so every swap of e.g.                *)
(* `memory :> bignum(z,4)` with a register is re-proved from scratch.  A       *)
(* swap theorem is a function of the pair alone and is proved by the kernel    *)
(* once; here it is also remembered once.                                     *)
let tekmerion_swap_cache = ref ([]: (term * thm) list)
in
let TEKMERION_SWAP_CONV tm =
  try assoc tm !tekmerion_swap_cache
  with Failure _ ->
    let th = ASSIGNS_SWAP_CONV tm in
    tekmerion_swap_cache := (tm,th) :: !tekmerion_swap_cache;
    th
in
(* relational.ml:ASSIGNS_MOVE_BACK_CONV with the swap conversion passed in. *)
let rec TEKMERION_MOVE_BACK swcv acv tm =
  try let th0 = GEN_REWRITE_CONV I [GSYM SEQ_ASSOC] tm in
      let ltm,rtm = dest_comb(rand(concl th0)) in
      let (p,th1) = TEKMERION_MOVE_BACK swcv acv rtm in
      let th2 = TRANS th0 (AP_TERM ltm th1) in
      if p <> 0 then (p,th2) else
      let th3 = GEN_REWRITE_RULE RAND_CONV [SEQ_ASSOC] th2 in
      (try 1,CONV_RULE (RAND_CONV (LAND_CONV acv)) th3
       with Failure _ -> try
         let th4 = CONV_RULE (RAND_CONV (LAND_CONV swcv)) th3 in
         0,GEN_REWRITE_RULE RAND_CONV [GSYM SEQ_ASSOC] th4
       with Failure _ -> -1,th2)
  with Failure _ -> try 1,acv tm
  with Failure _ -> try 0,swcv tm
  with Failure _ -> -1,REFL tm
in
(* `(=) ,, r = r`, the rewrite MAYCHANGE_LID performs for the empty starter. *)
let TEKMERION_SEQ_ID_CONV tm =
  try PURE_REWRITE_CONV [SEQ_ID] tm with Failure _ -> REFL tm
in
(* Rebuild the MAYCHANGE-form frame from its node list. *)
let rec TEKMERION_FRAME_CHAIN sq = function
  | [n] -> n
  | n::rest -> mk_comb(mk_comb(sq,n),TEKMERION_FRAME_CHAIN sq rest)
  | [] -> failwith "TEKMERION_FRAME_CHAIN"
in
let tekmerion_frame_step = ref 0
in
let TEKMERION_MAYCHANGE_UPDATE_RULE uth th =
  let spine = lhand(concl uth) in
  let rec is_write tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),_),_),_) -> true
    | _ -> false in
  if not (is_write spine) then begin
    (* no write in this step: the frame is carried unchanged *)
    if !TEKMERION_MEASURE then
      Printf.printf "LEVER frame step=%d components=%d\n%!"
        !tekmerion_frame_step
        (List.length (TEKMERION_FRAME_COMPONENTS (rator(rator(concl th)))));
    EQ_MP (AP_TERM (rator(concl th)) uth) th
  end else
  let frame = rator(rator(concl th)) in
  let nodes0 = List.filter
    (fun n -> TEKMERION_NODE_COMPONENT n <> None)
    (TEKMERION_FRAME_NODES frame) in
  (* canonicalise the incoming frame once, for the whole write list *)
  let lth = MAYCHANGE_CANON_CONV frame in
  let acur0 = rand(concl lth) in
  let comps0 = TEKMERION_FRAME_COMPONENTS frame in
  if not (TEKMERION_FRAME_COMPONENTS acur0 = comps0) then
    failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: frame is not canonicalisable";
  let anodes0 = List.filter
    (fun n -> TEKMERION_NODE_COMPONENT n <> None)
    (TEKMERION_FRAME_NODES acur0) in
  (* thread (theorem, canonical frame, its nodes, the shipped-form nodes, the
     component list, the sequencing relation, the step certificate) *)
  let rec step st tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),c),y),s) ->
        let (th_cur,acur,anodes,nodes,comps,sqo) = step st s in
        let th1 = ISPECL [c;y] (MATCH_MP MAYCHANGE_WRITE th_cur) in
        let pred = rator(rator(concl th1)) in
        let sq = match sqo with Some q -> q | None -> rator(rator pred) in
        let item = rand pred in
        let ithm = MAYCHANGE_CANON_CONV item in
        let ac = rand(concl ithm) in
        let cmp = match ac with
                    Comb(Const("ASSIGNS",_),cc) -> cc
                  | _ -> failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: item" in
        (* (acur ,, MAYCHANGE [c]) = (acur ,, ASSIGNS c) *)
        let pth = MK_COMB(AP_TERM sq (REFL acur),ithm) in
        let pair = mk_comb(mk_comb(sq,acur),ac) in
        (* the same element sequence in canonical (right-associative) form *)
        let appended () =
          let rea =
            GEN_REWRITE_CONV TOP_DEPTH_CONV [GSYM SEQ_ASSOC] pair in
          (TRANS pth rea, rand(concl rea), anodes @ [ac], nodes @ [item],
           comps @ [cmp]) in
        let res =
          if anodes = [] then
            (* first component: the identity is dropped, as MAYCHANGE_LID does *)
            (TRANS pth (TEKMERION_SEQ_ID_CONV pair),
             ac, [ac], [item], [cmp])
          else if exists (fun e -> aconv e cmp) comps then
            (* already allowed: absorb it; the frame term does not change *)
            let n,eth = TEKMERION_MOVE_BACK TEKMERION_SWAP_CONV
                          ASSIGNS_IDEMPOT_CONV pair in
            if n = 1 && aconv (rand(concl eth)) acur then
              (TRANS pth eth, acur, anodes, nodes, comps)
            else appended ()
          else appended () in
        let (eq,acur',anodes',nodes',comps') = res in
        (CONV_RULE(RATOR_CONV(RATOR_CONV (K eq))) th1,
         acur',anodes',nodes',comps',Some sq)
    | _ -> st in
  let inf = (CONV_RULE(RATOR_CONV(RATOR_CONV (K lth))) th,
             acur0,anodes0,nodes0,comps0,None) in
  let (th_cur,acur,_,nodes,_,sqo) = step inf spine in
  let sq = match sqo with
             Some q -> q
           | None -> failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: no write" in
  if !TEKMERION_MEASURE then
    Printf.printf "LEVER frame step=%d components=%d\n%!"
      !tekmerion_frame_step
      (List.length (TEKMERION_FRAME_COMPONENTS acur));
  (* back to the shipped MAYCHANGE form, one conversion for the whole step *)
  let mth = MAYCHANGE_CANON_CONV (TEKMERION_FRAME_CHAIN sq nodes) in
  if not (rand(concl mth) = acur) then
    failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: frame bookkeeping";
  let th' = CONV_RULE(RATOR_CONV(RATOR_CONV (K (SYM mth)))) th_cur in
  EQ_MP (AP_TERM (rator(concl th')) uth) th'
in
let TEKMERION_MAYCHANGE_STATE_UPDATE_TAC =
  DISCH_THEN(fun uth ->
    MP_TAC uth THEN
    FIRST_X_ASSUM(ASSUME_TAC o TEKMERION_MAYCHANGE_UPDATE_RULE uth o
           check(maychange_term o concl)))
in
(* arm.ml:ARM_STEP_TAC with the substitutions above. *)
let TEKMERION_ARM_STEP_TAC (mc_length_th,decode_ths) (subths:thm list) sname
      (store_inst_term_to: term ref option)
      (strip_component_tac: thm_tactic) =
  let live =
    match Sys.getenv_opt "TEKMERION_LIVENESS" with
      Some "0" ->
        if !TEKMERION_MEASURE && not !tekmerion_liveness_disabled_reported then begin
          tekmerion_liveness_disabled_reported := true;
          Printf.printf "LEVER liveness on=0 reason=disabled\n%!"
        end;
        None
    | _ -> TEKMERION_LIVENESS decode_ths in
  let step =
    try int_of_string(String.sub sname 1 (String.length sname - 1))
    with _ -> 0 in
  let inf0 = !TEKMERION_INF () in
  let inf1 = ref inf0 in
  ARM_BASIC_STEP_TAC decode_ths sname store_inst_term_to THEN
  NONSELFMODIFYING_STATE_UPDATE_TAC
    (MATCH_MP aligned_bytes_loaded_update mc_length_th) THEN
  MAP_EVERY (TEKMERION_TRY o NONSELFMODIFYING_STATE_UPDATE_TAC o
    MATCH_MP aligned_bytes_loaded_update o CONJUNCT1) subths THEN
  (fun g -> inf1 := !TEKMERION_INF (); ALL_TAC g) THEN
  TEKMERION_ASSUMPTION_STATE_UPDATE_TAC live step THEN
  (fun g ->
     if !TEKMERION_MEASURE then
       Printf.printf "TEKMERION_LIVE step=%d assume_cost=%d\n%!" step
         (!TEKMERION_INF () - !inf1);
     ALL_TAC g) THEN
  (fun g -> tekmerion_frame_step := step; ALL_TAC g) THEN
  TEKMERION_MAYCHANGE_STATE_UPDATE_TAC THEN
  DISCH_THEN(fun th ->
    let thl = STATE_UPDATE_NEW_RULE th in
    if thl = [] then ALL_TAC else
    MP_TAC(end_itlist CONJ thl) THEN
    ASSEMBLER_SIMPLIFY_TAC THEN
    strip_component_tac th)
in
let TEKMERION_ARM_VERBOSE_STEP_TAC (exth1,exth2) sname g =
  TEKMERION_ARM_STEP_TAC (exth1,exth2) [] sname None (K STRIP_TAC) g
in
let TEKMERION_ARM_SINGLE_STEP_TAC th s =
  time (TEKMERION_ARM_VERBOSE_STEP_TAC th s) THEN
  DISCARD_OLDSTATE_TAC s THEN
  CLARIFY_TAC
in
let TEKMERION_ARM_XACCSTEP_TAC th excs aflag s =
  TEKMERION_ARM_SINGLE_STEP_TAC th s THEN
  (if aflag then TRY(ACCUMULATEX_ARITH_TAC excs s THEN CLARIFY_TAC)
   else ALL_TAC)
in
let TEKMERION_ARM_XACCSTEPS_TAC th excs anums snums =
  MAP_EVERY
   (fun n -> TEKMERION_ARM_XACCSTEP_TAC th excs (mem n anums) ("s"^string_of_int n))
   snums
in
let TEKMERION_ARM_ACCSTEPS_TAC th anums snums =
  TEKMERION_ARM_XACCSTEPS_TAC th [`SP`] anums snums THEN
  (fun g ->
     if !TEKMERION_MEASURE then
       Printf.printf "LEVER supersede fired=%d\n%!" !tekmerion_supersede_fired;
     ALL_TAC g)
in
(* tools/bridge_signed.ml — the signed, mixed-width arithmetic step.
 *
 * The schoolbook column-sum engine (tools/bridge_mul.ml) is an unsigned
 * additive convolution over 64x64 partial products.  The ARM `fastmul`
 * Karatsuba objects are outside it for three reasons, proved here as reusable
 * kernel-checked facts (0 hypotheses, no new axioms):
 *
 *  (1) their diagonal squares are built from three 32x32 `umull`s with a
 *      `lsl #33` accumulate and an `lsr #31` carry, not one 64x64 product;
 *  (2) their middle term is a *subtracted* difference carried through
 *      `SUBS/SBCS/CSETM/EOR/...`, i.e. a borrow chain, so the limbs are
 *      signed intermediate values even though the machine words are unsigned;
 *  (3) they recombine by the Karatsuba identity
 *          (l + B*h)^2 = B^2*h^2 + l^2 + B*(h^2 + l^2 - (l-h)^2)
 *      rather than the schoolbook convolution.
 *
 * The lemmas below are the mathematical content of those three steps.  They
 * are stated in the exact vocabulary the decoded slices use (`word`,
 * `word_zx`, `word_ushr`, `2 EXP`, `bitval`) so the emitter can substitute
 * them into a simulated-state proof without a per-task script.
 * Kept in its own file (bridge_mul/bridge_half precedent) so tools/bridge.ml
 * stays byte-identical.  See research/receipts/xcii12-karatsuba-signed.md.
 *)

(* ------------------------------------------------------------------------- *)
(* (1) Mixed-width lift: the exact 32x32 `umull`.                            *)
(*     `umull wd, wn, wm` produces `word(0 + val wn * val wm)` in a 64-bit    *)
(*     register; its value is the full 32x32 product (no truncation), because *)
(*     the product of two < 2^32 values is < 2^64.  This is the widening     *)
(*     analogue of MUL_PARTIAL_LIFT's 64x64 `mul` low half.                   *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_UMULL32_LIFT = prove
 (`!x y. val(word(0 + val(x:int32) * val(y:int32)):int64) = val x * val y`,
  REPEAT GEN_TAC THEN REWRITE_TAC[ADD_CLAUSES; VAL_WORD_EQ_EQ] THEN
  REWRITE_TAC[DIMINDEX_64; ARITH_RULE `2 EXP 64 = 2 EXP 32 * 2 EXP 32`] THEN
  MATCH_MP_TAC LT_MULT2 THEN
  REWRITE_TAC[GSYM DIMINDEX_32; VAL_BOUND])
in
(* ------------------------------------------------------------------------- *)
(* (1b) The `lsl #33` accumulate law.  The diagonal construction shifts the  *)
(*      cross half-product left by 33 and keeps the low 64 bits, then        *)
(*      recovers the carry as the bits above 31.                             *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_SHL33_MOD = prove
 (`!n. (2 EXP 33 * n) MOD 2 EXP 64 = 2 EXP 33 * n MOD 2 EXP 31`,
  REWRITE_TAC[GSYM MOD_MULT2] THEN ARITH_TAC)
in
(* ------------------------------------------------------------------------- *)
(* (1c) Splitting a 64-bit word into its two 32-bit halves.                   *)
(*      `val x = 2^32 * val(high half) + val(low half)`.  This is what turns  *)
(*      the three 32x32 products back into the 64-bit operand the diagonal   *)
(*      square is about.                                                     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_WORD_SPLIT32 = prove
 (`!x. 2 EXP 32 * val(word_zx(word_ushr x 32):int32) + val(word_zx x:int32) =
       val(x:int64)`,
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_ZX_GEN; DIMINDEX_32] THEN
  GEN_TAC THEN REWRITE_TAC[GSYM MOD_MULT_MOD; GSYM EXP_ADD] THEN
  CONV_TAC(ONCE_DEPTH_CONV NUM_ADD_CONV) THEN
  MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[VAL_BOUND_64])
in
(* ------------------------------------------------------------------------- *)
(* (1d) The diagonal recombination: the three 32x32 products (low^2,          *)
(*      low*high shifted by 33, high^2 shifted by 64) sum to the 64-bit        *)
(*      square.  Stated over reals so the caller can feed it straight to      *)
(*      REAL_RING/REAL_ARITH after the numeric split of BRIDGE_WORD_SPLIT32.  *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_SQR2_DIAGONAL = REAL_RING
 (`!(lo:real) (hi:real).
     (lo + &2 pow 32 * hi) pow 2 =
      lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`)
in
(* The same fact in the machine's own vocabulary: the 64-bit value of the
 * split word squares to the three lifted 32-bit products. *)
let BRIDGE_SQR2_SPLIT = prove
 (`!(x:int64) (lo:real) (hi:real).
     &(val x) = lo + &2 pow 32 * hi
     ==> &(val x) * &(val x) =
         lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`,
  REPEAT GEN_TAC THEN DISCH_THEN SUBST1_TAC THEN
  MATCH_ACCEPT_TAC
   (REAL_RING
     `(lo + &2 pow 32 * hi) * (lo + &2 pow 32 * hi) =
      lo * lo + &2 pow 33 * (hi * lo) + &2 pow 64 * (hi * hi)`))
in
(* ------------------------------------------------------------------------- *)
(* (2) Signed/borrow telescoping.                                            *)
(*     A borrow-carrying subtraction produces words whose (unsigned) value D  *)
(*     represents x - y plus a `2^W` borrow term.  Subtracting the borrow     *)
(*     term recovers the exact integer difference x - y, which may be         *)
(*     negative; the machine keeps the borrow in a flag so the words stay     *)
(*     unsigned.  This is the local step; composing it over the limb chain    *)
(*     telescopes the borrows into the single final flag used below.          *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_BORROW_TELESCOPE = prove
 (`!W (X:real) (Y:real) (D:real) (b:bool).
     (if b then X + &2 pow W = Y + D else X = Y + D)
     ==> D - &2 pow W * &(bitval b) = X - Y`,
  REPEAT GEN_TAC THEN
  ASM_CASES_TAC `b:bool` THEN ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
  REAL_ARITH_TAC)
in
(* The magnitude the sign-magnitude correction produces in the borrowed case:
 * when x < y the words d and the borrow flag are turned into 2^W - d, which
 * is the positive difference y - x.  Stated over naturals with the borrow
 * equation, so it composes with BRIDGE_BORROW_TELESCOPE. *)
let BRIDGE_BORROW_MAGNITUDE = prove
 (`!W (x:real) (y:real) (d:real).
     x < y /\ x + &2 pow W = y + d
     ==> &2 pow W - d = y - x`,
  REPEAT GEN_TAC THEN REAL_ARITH_TAC)
in
(* ------------------------------------------------------------------------- *)
(* (3) Karatsuba recombination.                                              *)
(*     The identity the decoded slice computes: with B = 2^(64 * limbs/2),    *)
(*     (l + B*h)^2 = B^2*h^2 + l^2 + B*(h^2 + l^2 - (l-h)^2).                 *)
(*     The middle bracket is (l+h)^2 - l^2 - h^2 = 2lh, but the object        *)
(*     evaluates it as h^2+l^2-(l-h)^2 with the squared difference subtracted *)
(*     (see the decoded slice: the middle square is subtracted, not added).   *)
(*     `B` is left general; the caller instantiates it at 2^(64*limbs/2).     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_KARATSUBA_RECOMBINE = REAL_RING
 (`!(l:real) (h:real) (B:real).
     (l + B * h) pow 2 =
      B pow 2 * h pow 2 + l pow 2 + B * (h pow 2 + l pow 2 - (l - h) pow 2)`)
in
(* The same identity with B a power of two, which is how the object's
 * `2^128`/`2^256` split instantiates it. *)
let BRIDGE_KARATSUBA_RECOMBINE_POW2 = REAL_RING
 (`!(l:real) (h:real) k.
     (l + &2 pow k * h) pow 2 =
      (&2 pow k) pow 2 * h pow 2 + l pow 2 +
      &2 pow k * (h pow 2 + l pow 2 - (l - h) pow 2)`)
in
(* ------------------------------------------------------------------------- *)
(* (4) The signed-product composition.                                       *)
(*                                                                           *)
(* The 2x2 `muldiffn` product turns a sign-magnitude difference into a       *)
(* PRODUCT: each half is `subs/cneg/csetm` (magnitude plus borrow mask), the *)
(* cross is `cinv/eor` and the sign register is added through `adcs/adc`, so *)
(* the signed middle term is `(-1)^sgn * |x1-x0| * |y0-y1|`.  These three    *)
(* lemmas are the arithmetic core.  They are the upstream `lemma0`/`lemma1`/ *)
(* `lemma2` from `arm/proofs/bignum_mul_4_8.ml`, ported unchanged and proved *)
(* here (0 hypotheses), so the composition does not rely on the benchmark    *)
(* setup's cheated copies.                                                   *)
(* ------------------------------------------------------------------------- *)

(* `(p,q) |-> (p + m, q + m) + (0,m)` with `m` the borrow mask: the magnitude
 * of the sign-magnitude difference, i.e. the value the `eor/subs/sbc`
 * conversion leaves. *)
let BRIDGE_SIGN_MAGNITUDE_DIFF = prove
 (`!x0 x1:int64.
        &(val(if val x0 <= val x1 then word_sub x1 x0
         else word_neg(word_sub x1 x0))):real = abs(&(val x1) - &(val x0))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[WORD_NEG_SUB; REAL_ARITH
   `abs(x - y):real = if y <= x then x - y else y - x`] THEN
  COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[REAL_OF_NUM_CLAUSES; NOT_LE]) THEN
  ASM_SIMP_TAC[VAL_WORD_SUB_CASES; LT_IMP_LE; REAL_OF_NUM_SUB])
in
(* The sign register itself: `cinv` turns the x-borrow mask and the y-borrow
 * mask into the product's sign mask, `word_neg(word(bitval ...))`, which is
 * `0` or `2^64-1`. *)
let BRIDGE_SIGN_REGISTER = prove
 (`!(x0:num) x1 (y0:num) y1.
       (if y0 <= y1
        then if x1 <= x0 then word 0 else word 18446744073709551615
        else word_not
         (if x1 <= x0 then word 0 else word 18446744073709551615)):int64 =
   word_neg(word(bitval(y0 <= y1 <=> x0 < x1)))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[GSYM NOT_LE] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) THEN
  CONV_TAC WORD_REDUCE_CONV)
in
(* The product of two sign-magnitude differences.  This is the composition of
 * BRIDGE_SIGN_MAGNITUDE_DIFF over both factors: the machine multiplies the two
 * magnitude words the `eor/subs/sbc` conversion leaves, and the sign of the
 * product is the `bitval` of the two borrow predicates.  It is the upstream
 * `lemma2` of the ADK/square 6_12 proofs, re-proved here (0 hypotheses) so the
 * single-simulation close does not depend on the benchmark setup's copy. *)
let BRIDGE_SIGN_MAGNITUDE_PRODUCT = prove
 (`!(x0:int64) (x1:int64) (y0:int64) (y1:int64).
        &(val(if val x1 <= val x0 then word_sub x0 x1
              else word_neg (word_sub x0 x1))) *
        &(val(if val y0 <= val y1 then word_sub y1 y0
              else word_neg (word_sub y1 y0))):real =
        --(&1) pow bitval(val y0 <= val y1 <=> val x0 < val x1) *
        (&(val x0) - &(val x1)) * (&(val y1) - &(val y0))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[GSYM NOT_LE; WORD_NEG_SUB] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) THEN
  REPEAT(FIRST_X_ASSUM(ASSUME_TAC o MATCH_MP (ARITH_RULE
   `~(m:num <= n) ==> n <= m /\ ~(m <= n)`))) THEN
  ASM_SIMP_TAC[VAL_WORD_SUB_CASES; GSYM REAL_OF_NUM_SUB] THEN
  REAL_ARITH_TAC)
in
(* The weighted identity with the signed middle term:                        *)
(*   (x0 + p*x1)(y0 + p*y1) = x0y0 + p^2 x1y1                                 *)
(*     + p*(x0y0 + x1y1 + (-1)^sgn * |x1-x0| * |y0-y1|).                      *)
(* This is the product form of the Karatsuba recombination (the square route  *)
(* subtracts `(l-h)^2`; the product route adds the signed cross difference).  *)
let BRIDGE_KARATSUBA_PRODUCT = prove
 (`!p x0 x1 y0 y1:real.
    (x0 + p * x1) * (y0 + p * y1) =
    x0 * y0 + p pow 2 * x1 * y1 +
    p * (x0 * y0 + x1 * y1 +
         --(&1) pow bitval(y1 <= y0 <=> x1 < x0) *
         abs(x1 - x0) * abs(y0 - y1))`,
  REPEAT GEN_TAC THEN
  MAP_EVERY ASM_CASES_TAC [`y1:real <= y0`; `x1:real < x0`] THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN ASM_REAL_ARITH_TAC)
in
(fun g ->
  try
    (let tekmerion_shl32_mod = prove
 (`!n. (2 EXP 32 * n) MOD 2 EXP 64 = 2 EXP 32 * n MOD 2 EXP 32`,
  REWRITE_TAC[GSYM MOD_MULT2] THEN ARITH_TAC) in
MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `y:int64`; `a:num`; `b:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ENSURES_INIT_TAC "s0" THEN
BIGNUM_LDIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0` THEN
BIGNUM_LDIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0` THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [9;11;12;14] (1--14) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_UMULL32_LIFT; tekmerion_shl32_mod; VAL_WORD_USHR; VAL_WORD_SHL; DIMINDEX_64]) THEN
SUBGOAL_THEN
 `&2 pow 64 * &(val(sum_s14:int64)) + &(val(sum_s12:int64)):real =
  &(val(x_0:int64)) * &(val(y_0:int64))`
 MP_TAC THENL
 [MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
  EXISTS_TAC `128` THEN EXISTS_TAC `&0:real` THEN
  CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[INTEGER_CLOSED] THEN
  MAP_EVERY (SUBST_ALL_TAC o SYM o C SPEC BRIDGE_WORD_SPLIT32)
   [`x_0:int64`; `y_0:int64`] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[GSYM REAL_OF_NUM_CLAUSES; REAL_OF_NUM_DIV]) THEN
  ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC;
  ACCUMULATOR_POP_ASSUM_LIST(K ALL_TAC) THEN DISCH_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [15;20;21;25;27;28;29;32;34;35] (15--35) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_SIGN_MAGNITUDE_DIFF; BRIDGE_SIGN_REGISTER]) THEN
ABBREV_TAC `p_lo = bignum_of_wordlist[sum_s12; sum_s32]` THEN
ABBREV_TAC `p_hi = bignum_of_wordlist[sum_s34; sum_s35]` THEN
SUBGOAL_THEN
 `2 EXP 128 * p_hi + p_lo =
 bignum_of_wordlist[x_0; x_1] * bignum_of_wordlist[y_0; y_1]`
 ASSUME_TAC THENL
 [MAP_EVERY EXPAND_TAC ["p_lo"; "p_hi"] THEN
  REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[REAL_MUL_RZERO; REAL_ADD_RID] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `256` THEN EXISTS_TAC `&0:real` THEN
ASM_REWRITE_TAC[INTEGER_CLOSED] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
REWRITE_TAC[BRIDGE_KARATSUBA_PRODUCT; REAL_OF_NUM_LE; REAL_OF_NUM_LT] THEN
ACCUMULATOR_POP_ASSUM_LIST(fun thl ->
  MP_TAC(end_itlist CONJ(rev thl)) THEN
  REWRITE_TAC[WORD_XOR_MASK] THEN
  REWRITE_TAC[REAL_OF_NUM_LT; REAL_OF_NUM_LE; GSYM NOT_LE] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) THEN
  CONV_TAC(DEPTH_CONV WORD_NUM_RED_CONV) THEN
  REWRITE_TAC[REAL_VAL_WORD_NOT; DIMINDEX_64] THEN
  DISCH_THEN(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
  CONV_TAC(RAND_CONV REAL_POLY_CONV) THEN
  REWRITE_TAC(filter(is_ratconst o rand o concl) (DECARRY_RULE thl)) THEN
  REAL_INTEGER_TAC);
  DISCARD_MATCHING_ASSUMPTIONS [`word a = b`]] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [44;46;47;49] (36--49) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_UMULL32_LIFT; tekmerion_shl32_mod; VAL_WORD_USHR; VAL_WORD_SHL; DIMINDEX_64]) THEN
SUBGOAL_THEN
 `&2 pow 64 * &(val(sum_s49:int64)) + &(val(sum_s47:int64)):real =
  &(val(x_2:int64)) * &(val(y_2:int64))`
 MP_TAC THENL
 [MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
  EXISTS_TAC `128` THEN EXISTS_TAC `&0:real` THEN
  CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[INTEGER_CLOSED] THEN
  MAP_EVERY (SUBST_ALL_TAC o SYM o C SPEC BRIDGE_WORD_SPLIT32)
   [`x_2:int64`; `y_2:int64`] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[GSYM REAL_OF_NUM_CLAUSES; REAL_OF_NUM_DIV]) THEN
  ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC;
  ACCUMULATOR_POP_ASSUM_LIST(K ALL_TAC) THEN DISCH_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [50;55;56;60;62;63;64;67;69;70] (50--70) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_SIGN_MAGNITUDE_DIFF; BRIDGE_SIGN_REGISTER]) THEN
ABBREV_TAC `p_mid = bignum_of_wordlist[sum_s47; sum_s67; sum_s69; sum_s70]` THEN
SUBGOAL_THEN
 `p_mid = bignum_of_wordlist[x_2; x_3] * bignum_of_wordlist[y_2; y_3]`
 ASSUME_TAC THENL
 [EXPAND_TAC "p_mid" THEN
  REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[REAL_MUL_RZERO; REAL_ADD_RID] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `256` THEN EXISTS_TAC `&0:real` THEN
ASM_REWRITE_TAC[INTEGER_CLOSED] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
REWRITE_TAC[BRIDGE_KARATSUBA_PRODUCT; REAL_OF_NUM_LE; REAL_OF_NUM_LT] THEN
ACCUMULATOR_POP_ASSUM_LIST(fun thl ->
  MP_TAC(end_itlist CONJ(rev thl)) THEN
  REWRITE_TAC[WORD_XOR_MASK] THEN
  REWRITE_TAC[REAL_OF_NUM_LT; REAL_OF_NUM_LE; GSYM NOT_LE] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) THEN
  CONV_TAC(DEPTH_CONV WORD_NUM_RED_CONV) THEN
  REWRITE_TAC[REAL_VAL_WORD_NOT; DIMINDEX_64] THEN
  DISCH_THEN(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
  CONV_TAC(RAND_CONV REAL_POLY_CONV) THEN
  REWRITE_TAC(filter(is_ratconst o rand o concl) (DECARRY_RULE thl)) THEN
  REAL_INTEGER_TAC);
  DISCARD_MATCHING_ASSUMPTIONS [`word a = b`]] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [73;74;77;78;81;83;85;87] (71--88) THEN
RULE_ASSUM_TAC(REWRITE_RULE[WORD_UNMASK_64]) THEN
MAP_EVERY ABBREV_TAC
 [`sgnr <=> ~(carry_s78 <=> carry_s74)`;
  `xmag = bignum_of_wordlist[sum_s81; sum_s83]`;
  `ymag = bignum_of_wordlist[sum_s85; sum_s87]`] THEN
SUBGOAL_THEN
 `(&(bignum_of_wordlist[x_2; x_3]) - &(bignum_of_wordlist[x_0; x_1])) * (&(bignum_of_wordlist[y_0; y_1]) - &(bignum_of_wordlist[y_2; y_3])):real =
  --(&1) pow bitval sgnr * &xmag * &ymag`
 ASSUME_TAC THENL
 [SUBGOAL_THEN
 `&(bignum_of_wordlist[x_2; x_3]):real - &(bignum_of_wordlist[x_0; x_1]) =
  --(&1) pow bitval carry_s74 * &xmag`
 ASSUME_TAC THENL
 [SUBGOAL_THEN `carry_s74 <=> bignum_of_wordlist[x_2; x_3] < bignum_of_wordlist[x_0; x_1]` (SUBST_ALL_TAC) THENL
   [MATCH_MP_TAC FLAG_FROM_CARRY_LT THEN
    EXISTS_TAC `128` THEN
    REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
    ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
    REWRITE_TAC[REAL_BITVAL_NOT; REAL_VAL_WORD_MASK; DIMINDEX_64] THEN
    DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN BOUNDER_TAC[];
    ALL_TAC] THEN
  REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN
  ASM_REWRITE_TAC[real_pow; REAL_MUL_LID] THEN
  REWRITE_TAC[REAL_ARITH `x - y:real = --(&1) pow 1 * z <=> y - x = z`] THEN
  MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
  EXISTS_TAC `128` THEN EXISTS_TAC `&0:real` THEN
  (CONJ_TAC THENL
    [MATCH_MP_TAC(REAL_ARITH
      `y:real <= x /\ (&0 <= x /\ x < e) /\ (&0 <= y /\ y < e)
       ==> &0 <= x - y /\ x - y < e`) THEN
     ASM_SIMP_TAC[REAL_OF_NUM_CLAUSES; LT_IMP_LE;
                  ARITH_RULE `~(a:num < b) ==> b <= a`] THEN
     REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
     CONJ_TAC THEN BOUNDER_TAC[];
     ALL_TAC] THEN
   EXPAND_TAC "xmag" THEN
   REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
   CONJ_TAC THENL [BOUNDER_TAC[]; REWRITE_TAC[INTEGER_CLOSED]]) THEN
  ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ) THEN
  ASM_REWRITE_TAC[WORD_XOR_MASK] THEN
  REWRITE_TAC[REAL_VAL_WORD_NOT; BITVAL_CLAUSES; DIMINDEX_64] THEN
  DISCH_THEN(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC;
  ALL_TAC] THEN
  SUBGOAL_THEN
 `&(bignum_of_wordlist[y_0; y_1]):real - &(bignum_of_wordlist[y_2; y_3]) =
  --(&1) pow bitval carry_s78 * &ymag`
 ASSUME_TAC THENL
 [SUBGOAL_THEN `carry_s78 <=> bignum_of_wordlist[y_0; y_1] < bignum_of_wordlist[y_2; y_3]` (SUBST_ALL_TAC) THENL
   [MATCH_MP_TAC FLAG_FROM_CARRY_LT THEN
    EXISTS_TAC `128` THEN
    REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
    ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
    REWRITE_TAC[REAL_BITVAL_NOT; REAL_VAL_WORD_MASK; DIMINDEX_64] THEN
    DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN BOUNDER_TAC[];
    ALL_TAC] THEN
  REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN
  ASM_REWRITE_TAC[real_pow; REAL_MUL_LID] THEN
  REWRITE_TAC[REAL_ARITH `x - y:real = --(&1) pow 1 * z <=> y - x = z`] THEN
  MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
  EXISTS_TAC `128` THEN EXISTS_TAC `&0:real` THEN
  (CONJ_TAC THENL
    [MATCH_MP_TAC(REAL_ARITH
      `y:real <= x /\ (&0 <= x /\ x < e) /\ (&0 <= y /\ y < e)
       ==> &0 <= x - y /\ x - y < e`) THEN
     ASM_SIMP_TAC[REAL_OF_NUM_CLAUSES; LT_IMP_LE;
                  ARITH_RULE `~(a:num < b) ==> b <= a`] THEN
     REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
     CONJ_TAC THEN BOUNDER_TAC[];
     ALL_TAC] THEN
   EXPAND_TAC "ymag" THEN
   REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
   CONJ_TAC THENL [BOUNDER_TAC[]; REWRITE_TAC[INTEGER_CLOSED]]) THEN
  ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ) THEN
  ASM_REWRITE_TAC[WORD_XOR_MASK] THEN
  REWRITE_TAC[REAL_VAL_WORD_NOT; BITVAL_CLAUSES; DIMINDEX_64] THEN
  DISCH_THEN(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC;
  ALL_TAC] THEN
  FIRST_X_ASSUM(fun th -> GEN_REWRITE_TAC (LAND_CONV o LAND_CONV) [th]) THEN
  FIRST_X_ASSUM(fun th -> GEN_REWRITE_TAC (LAND_CONV o RAND_CONV) [th]) THEN
  EXPAND_TAC "sgnr" THEN REWRITE_TAC[BITVAL_NOT; BITVAL_IFF] THEN
  POP_ASSUM_LIST(K ALL_TAC) THEN REWRITE_TAC[bitval] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[]) THEN
  CONV_TAC NUM_REDUCE_CONV THEN REAL_ARITH_TAC;
  ALL_TAC] THEN
ACCUMULATOR_POP_ASSUM_LIST(K ALL_TAC) THEN
FIRST_X_ASSUM(MP_TAC o GEN_REWRITE_RULE RAND_CONV [WORD_XOR_MASKS]) THEN ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [89;90;91;92] (89--92) THEN
ABBREV_TAC `p_hi_lo = bignum_of_wordlist[sum_s89; sum_s90]` THEN
ABBREV_TAC `p_hi_hi = bignum_of_wordlist[sum_s91; sum_s92]` THEN
SUBGOAL_THEN
 `2 EXP 128 * p_hi_hi + p_hi_lo =
 bignum_of_wordlist[x_2; x_3] * bignum_of_wordlist[y_2; y_3] + p_hi`
 ASSUME_TAC THENL
 [MAP_EVERY EXPAND_TAC ["p_hi"; "p_hi_lo"; "p_hi_hi"] THEN
  MATCH_MP_TAC CONG_IMP_EQ THEN EXISTS_TAC `2 EXP 256` THEN
  CONJ_TAC THENL [CONV_TAC NUM_REDUCE_CONV THEN BOUNDER_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [CONV_TAC NUM_REDUCE_CONV THEN BOUNDER_TAC[]; ALL_TAC] THEN
  FIRST_X_ASSUM(fun th -> GEN_REWRITE_TAC (LAND_CONV o LAND_CONV) [SYM th]) THEN
  EXPAND_TAC "p_mid" THEN
  REWRITE_TAC[REAL_CONGRUENCE] THEN CONV_TAC NUM_REDUCE_CONV THEN
  REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
  ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC;
  ALL_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [93;95;100;101;105;107;108;109;112;114;115] (93--115) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_SIGN_MAGNITUDE_DIFF; BRIDGE_SIGN_REGISTER]) THEN
SUBGOAL_THEN
 `&xmag * &ymag:real = &(bignum_of_wordlist[mullo_s93; sum_s112; sum_s114; sum_s115])`
 SUBST_ALL_TAC THENL
 [MAP_EVERY EXPAND_TAC ["xmag"; "ymag"] THEN
  REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[REAL_MUL_RZERO; REAL_ADD_RID] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `256` THEN EXISTS_TAC `&0:real` THEN
ASM_REWRITE_TAC[INTEGER_CLOSED] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
REWRITE_TAC[BRIDGE_KARATSUBA_PRODUCT; REAL_OF_NUM_LE; REAL_OF_NUM_LT] THEN
ACCUMULATOR_POP_ASSUM_LIST(fun thl ->
  MP_TAC(end_itlist CONJ(rev thl)) THEN
  REWRITE_TAC[WORD_XOR_MASK] THEN
  REWRITE_TAC[REAL_OF_NUM_LT; REAL_OF_NUM_LE; GSYM NOT_LE] THEN
  REPEAT(COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) THEN
  CONV_TAC(DEPTH_CONV WORD_NUM_RED_CONV) THEN
  REWRITE_TAC[REAL_VAL_WORD_NOT; DIMINDEX_64] THEN
  DISCH_THEN(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
  CONV_TAC(RAND_CONV REAL_POLY_CONV) THEN
  REWRITE_TAC(filter(is_ratconst o rand o concl) (DECARRY_RULE thl)) THEN
  REAL_INTEGER_TAC);
  ACCUMULATOR_POP_ASSUM_LIST(K ALL_TAC) THEN
  DISCARD_MATCHING_ASSUMPTIONS [`word a = b`]] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_MUL_4_8_EXEC [116;117;118;119;120;121;124;126;128;130;131;132] (116--136) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
DISCARD_STATE_TAC "s136" THEN
REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `512` THEN EXISTS_TAC `&0:real` THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL
 [MAP_EVERY EXPAND_TAC ["a"; "b"] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN BOUNDER_TAC[];
  REWRITE_TAC[INTEGER_CLOSED]] THEN
SUBGOAL_THEN
 `&a * &b:real =
  (&1 + &2 pow 128) *
  (&p_lo + &2 pow 128 * &p_hi_lo + &2 pow 256 * &p_hi_hi) +
  &2 pow 128 *
  (&(bignum_of_wordlist[x_2; x_3]) - &(bignum_of_wordlist[x_0; x_1])) * (&(bignum_of_wordlist[y_0; y_1]) - &(bignum_of_wordlist[y_2; y_3]))`
 SUBST1_TAC THENL
 [MAP_EVERY UNDISCH_TAC
   [`2 EXP 128 * p_hi + p_lo =
 bignum_of_wordlist[x_0; x_1] * bignum_of_wordlist[y_0; y_1]`;
    `2 EXP 128 * p_hi_hi + p_hi_lo =
 bignum_of_wordlist[x_2; x_3] * bignum_of_wordlist[y_2; y_3] + p_hi`] THEN
  MAP_EVERY EXPAND_TAC ["a"; "b"] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; bignum_of_wordlist] THEN
  CONV_TAC REAL_RING;
  ASM_REWRITE_TAC[]] THEN
MAP_EVERY EXPAND_TAC ["p_lo"; "p_hi_lo"; "p_hi_hi"] THEN
REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; bignum_of_wordlist] THEN
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ) THEN
POP_ASSUM_LIST(K ALL_TAC) THEN
REWRITE_TAC[WORD_XOR_MASK] THEN COND_CASES_TAC THEN
ASM_REWRITE_TAC[REAL_VAL_WORD_NOT; BITVAL_CLAUSES; DIMINDEX_64] THEN
CONV_TAC WORD_REDUCE_CONV THEN CONV_TAC NUM_REDUCE_CONV THEN
REWRITE_TAC[BITVAL_CLAUSES] THEN DISCH_TAC THEN
FIRST_ASSUM(MP_TAC o end_itlist CONJ o DESUM_RULE o CONJUNCTS) THEN
DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_INTEGER_TAC) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_MUL_4_8_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
