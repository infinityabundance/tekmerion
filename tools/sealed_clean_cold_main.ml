(* sealed_clean_cold_main.ml -- cold single-obligation sealed-clean runner
   (T11.117.2).

   This executable is linked against the frozen sealed-clean image libraries
   (Hol_lib/Hol_loader/Bignum, X25_prelude_<arch>, X25_defs, X25_bignum_defs)
   and one generated pin module (Sealed_clean_meta).  Unlike the development
   fork server there is no fork, no socket, no parent state and no batch mode:
   the process is one cold obligation, verifies the frozen image manifest and
   plugin bytes, records the pre-plugin kernel-state fingerprint, loads the
   per-obligation .cmxs plugin with Dynlink, and exits.  The image allowlist,
   freeze digest, prohibited-token checks and preloaded-image trust fence are
   unchanged; Mont_help/Dev_moduli/target-proof modules are still refused. *)

(* ------------------------------------------------------------------------- *)
(* Self-contained SHA-256 (FIPS 180-4); no external process or library.      *)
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
       [!h0; !h1; !h2; !h3; !h4; !h5; !h6; !h7])

let read_binary_file path =
  let ic = open_in_bin path in
  let n = in_channel_length ic in
  let s = really_input_string ic n in
  close_in ic;
  s

let starts_with prefix s =
  let n = String.length prefix in
  String.length s >= n && String.sub s 0 n = prefix

let ends_with suffix s =
  let n = String.length suffix in
  let m = String.length s in
  m >= n && String.sub s (m - n) n = suffix

let contains_substring needle haystack =
  let n = String.length needle in
  let m = String.length haystack in
  if n = 0 then true
  else
    let rec scan i =
      if i + n > m then false
      else if String.sub haystack i n = needle then true
      else scan (i + 1)
    in
    scan 0

let fail_refused reason =
  Printf.eprintf "SEALED_CLEAN_COLD_REFUSED reason=%s\n%!" reason;
  exit 3

let rec walk_relative root prefix acc =
  let dir = if prefix = "" then root else Filename.concat root prefix in
  let entries = Sys.readdir dir in
  Array.fold_left
    (fun acc name ->
      let rel = if prefix = "" then name else prefix ^ "/" ^ name in
      let full = Filename.concat root rel in
      let st = Unix.lstat full in
      if st.Unix.st_kind = Unix.S_DIR then walk_relative root rel acc
      else rel :: acc)
    acc entries

let prohibited_env_vars =
  [ "LD_PRELOAD"; "LD_AUDIT"; "TEKMERION_PRELOADED_IMAGE";
    "TEKMERION_PRELOADED_IMAGE_PATH"; "MONT_HELP_IMAGE";
    "MONT_HELP_PATH"; "TEKMERION_DEV_IMAGE"; "TEKMERION_PRELOADED_IMAGE_MARKER" ]

let check_environment () =
  List.iter
    (fun name ->
      match Sys.getenv_opt name with
      | Some value when value <> "" ->
          fail_refused ("prohibited-env:" ^ name)
      | _ -> ())
    prohibited_env_vars;
  Array.iter
    (fun entry ->
      match String.index_opt entry '=' with
      | None -> ()
      | Some idx ->
          let value =
            String.sub entry (idx + 1) (String.length entry - idx - 1)
          in
          List.iter
            (fun token ->
              if token <> "" && contains_substring token value then
                fail_refused ("prohibited-env-value-token:" ^ token))
            Sealed_clean_meta.prohibited_plugin_tokens)
    (Unix.environment ())

let verify_image image_dir =
  let manifest_path = Filename.concat image_dir "manifest.json" in
  if not (Sys.file_exists manifest_path) then fail_refused "manifest-missing";
  let manifest_bytes = read_binary_file manifest_path in
  let got_manifest = sha256_hex manifest_bytes in
  if got_manifest <> Sealed_clean_meta.expected_manifest_sha256 then
    fail_refused ("manifest-sha256-mismatch:got=" ^ got_manifest);
  let allowed =
    List.map (fun (path, sha) -> (path, sha)) Sealed_clean_meta.allowed_files
  in
  let allowed_tbl = Hashtbl.create (List.length allowed) in
  List.iter (fun (path, sha) -> Hashtbl.replace allowed_tbl path sha) allowed;
  let actual = walk_relative image_dir "" [] |> List.sort compare in
  let actual_no_manifest =
    List.filter (fun p -> p <> "manifest.json") actual
  in
  let allowed_no_manifest =
    List.filter (fun (p, _) -> p <> "manifest.json") allowed
    |> List.map fst |> List.sort compare
  in
  if actual_no_manifest <> allowed_no_manifest then
    fail_refused "image-file-set-mismatch";
  List.iter
    (fun (rel, sha) ->
      let full = Filename.concat image_dir rel in
      let base = Filename.basename rel in
      if List.mem base Sealed_clean_meta.prohibited_file_names
         || starts_with "TEKMERION_PRELOADED_IMAGE_MARKER" base
      then fail_refused ("prohibited-file-name:" ^ rel);
      let data = read_binary_file full in
      let got = sha256_hex data in
      if got <> sha then fail_refused ("image-file-sha256-mismatch:" ^ rel);
      if starts_with "lib/" rel && ends_with ".ml" rel then
        List.iter
          (fun token ->
            if token <> "" && contains_substring token data then
              fail_refused ("prohibited-image-token:" ^ token ^ ":" ^ rel))
          Sealed_clean_meta.prohibited_image_tokens)
    allowed;
  List.iter
    (fun module_name ->
      List.iter
        (fun banned ->
          if module_name = banned
             || (banned <> ""
                 && starts_with banned module_name
                 && String.length module_name > String.length banned)
          then fail_refused ("prohibited-module:" ^ module_name))
        Sealed_clean_meta.prohibited_module_names)
    Sealed_clean_meta.allowed_modules;
  Printf.eprintf
    "SEALED_CLEAN_COLD_IMAGE_OK arch=%s manifest_sha256=%s freeze_digest=%s files=%d\n%!"
    Sealed_clean_meta.arch got_manifest Sealed_clean_meta.freeze_digest
    (List.length allowed)

let path_is_clean_abs p =
  starts_with "/" p
  && not (contains_substring "/../" p)
  && not (ends_with "/.." p)
  && not (contains_substring "/./" p)
  && not (contains_substring "\x00" p)

let path_under root path =
  let r = if ends_with "/" root then root else root ^ "/" in
  starts_with r path

let check_plugin_bytes data =
  let rec loop = function
    | [] -> `Ok
    | token :: rest ->
        if token <> "" && contains_substring token data then
          `Refuse ("prohibited-plugin-token:" ^ token)
        else loop rest
  in
  loop Sealed_clean_meta.prohibited_plugin_tokens

let proc_pgrp_sid () =
  let ic = open_in "/proc/self/stat" in
  let line = try input_line ic with exn -> close_in_noerr ic; raise exn in
  close_in ic;
  match String.rindex_opt line ')' with
  | None -> (0, 0)
  | Some idx ->
      let rest =
        String.sub line (idx + 1) (String.length line - idx - 1)
      in
      let fields =
        String.split_on_char ' ' rest |> List.filter (fun s -> s <> "")
      in
      match fields with
      | _state :: _ppid :: pgrp :: sid :: _ ->
          (int_of_string_opt pgrp |> Option.value ~default:0,
           int_of_string_opt sid |> Option.value ~default:0)
      | _ -> (0, 0)

let lines_digest lines =
  sha256_hex (String.concat "\n" (List.sort compare lines))

let kernel_fingerprint () =
  let cs =
    List.map (fun (n, ty) -> n ^ ":" ^ Hol_lib.string_of_type ty)
      (Hol_lib.constants ())
  in
  let axs =
    List.map (fun th -> Hol_lib.string_of_term (Hol_lib.concl th))
      (Hol_lib.axioms ())
  in
  let defs =
    List.map (fun th -> Hol_lib.string_of_term (Hol_lib.concl th))
      (Hol_lib.definitions ())
  in
  (List.length cs, List.length axs, List.length defs,
   lines_digest cs, lines_digest axs, lines_digest defs)

let write_file path data =
  let oc = open_out_bin path in
  output_string oc data;
  close_out oc

let () =
  let image = ref None and plugin = ref None and plugin_sha = ref None
  and isolation = ref None and workdir = ref None in
  let args = Array.to_list Sys.argv |> List.tl in
  let rec parse = function
    | [] -> ()
    | "--image" :: v :: tl -> image := Some v; parse tl
    | "--plugin" :: v :: tl -> plugin := Some v; parse tl
    | "--plugin-sha256" :: v :: tl -> plugin_sha := Some v; parse tl
    | "--isolation" :: v :: tl -> isolation := Some v; parse tl
    | "--workdir" :: v :: tl -> workdir := Some v; parse tl
    | other :: _ -> fail_refused ("bad-argument:" ^ other)
  in
  parse args;
  let image_dir =
    match !image with Some v -> v | None -> fail_refused "missing-image"
  in
  let plugin_path =
    match !plugin with Some v -> v | None -> fail_refused "missing-plugin"
  in
  let plugin_sha =
    match !plugin_sha with Some v -> v | None -> fail_refused "missing-plugin-sha256"
  in
  let isolation_path =
    match !isolation with Some v -> v | None -> fail_refused "missing-isolation"
  in
  let workdir =
    match !workdir with Some v -> v | None -> fail_refused "missing-workdir"
  in
  check_environment ();
  if not (path_is_clean_abs plugin_path) then fail_refused "bad-plugin-path";
  if not (ends_with ".cmxs" plugin_path) then fail_refused "plugin-not-cmxs";
  if not (path_is_clean_abs isolation_path) then fail_refused "bad-isolation-path";
  if not (path_is_clean_abs workdir) then fail_refused "bad-workdir-path";
  if not (Sys.file_exists workdir) then fail_refused "workdir-missing";
  let wst = Unix.stat workdir in
  if wst.Unix.st_kind <> Unix.S_DIR then fail_refused "workdir-not-directory";
  if wst.Unix.st_uid <> Unix.getuid () then fail_refused "workdir-wrong-owner";
  if wst.Unix.st_perm land 0o777 <> 0o700 then fail_refused "workdir-not-0700";
  if Array.length (Sys.readdir workdir) <> 0 then fail_refused "workdir-not-fresh";
  verify_image image_dir;
  if path_under image_dir plugin_path || path_under image_dir isolation_path
     || path_under image_dir workdir
  then fail_refused "path-inside-frozen-image";
  if not (Sys.file_exists plugin_path) then fail_refused "plugin-missing";
  let pst = Unix.stat plugin_path in
  if pst.Unix.st_kind <> Unix.S_REG then fail_refused "plugin-not-regular";
  if String.length plugin_sha <> 64 then fail_refused "bad-plugin-sha256";
  let plugin_data = read_binary_file plugin_path in
  if sha256_hex plugin_data <> plugin_sha then
    fail_refused "plugin-sha256-mismatch";
  (match check_plugin_bytes plugin_data with
   | `Refuse r -> fail_refused r
   | `Ok -> ());
  Unix.chdir workdir;
  let pgid, sid = proc_pgrp_sid () in
  let (nc, na, nd, dc, da, dd) = kernel_fingerprint () in
  Printf.eprintf
    "===COLD_KERNEL_STATE_BEFORE=== constants=%d axioms=%d definitions=%d \
constants_sha256=%s axioms_sha256=%s definitions_sha256=%s\n%!"
    nc na nd dc da dd;
  let iso =
    Printf.sprintf
      "isolation_mode=cold\nisolation_pid=%d\nisolation_ppid=%d\n\
isolation_pgid=%d\nisolation_sid=%d\nisolation_cwd=%s\n\
isolation_plugin_sha256=%s\nisolation_manifest_sha256=%s\n\
isolation_freeze_digest=%s\nisolation_kernel_state_constants=%d\n\
isolation_kernel_state_axioms=%d\nisolation_kernel_state_definitions=%d\n\
isolation_kernel_state_constants_sha256=%s\n\
isolation_kernel_state_axioms_sha256=%s\n\
isolation_kernel_state_definitions_sha256=%s\n"
      (Unix.getpid ()) (Unix.getppid ()) pgid sid workdir plugin_sha
      Sealed_clean_meta.expected_manifest_sha256 Sealed_clean_meta.freeze_digest
      nc na nd dc da dd
  in
  write_file isolation_path iso;
  (try Dynlink.loadfile plugin_path with
   | Dynlink.Error e ->
       Printf.eprintf "===COLD_PLUGIN_EXCEPTION=== dynlink:%s\n%!"
         (Dynlink.error_message e);
       flush_all ();
       exit 4
   | exn ->
       Printf.eprintf "===COLD_PLUGIN_EXCEPTION=== %s\n%!"
         (Printexc.to_string exn);
       flush_all ();
       exit 4);
  Printf.eprintf "===COLD_DONE===\n%!";
  flush_all ()
