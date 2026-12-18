(* sealed_clean_fork_server.ml -- warm single-threaded fork server over the
   sealed-clean HOL/kernel image (T11.116.3, bounded batch in T11.116.4).

   The parent process is linked ONLY against the allowlisted sealed-clean
   image: the stamped Hol_lib/Hol_loader kernel, the approved machine-semantics
   and generic-tactic prelude for one architecture, X25_defs and the approved
   generic definitions X25_bignum_defs.  No Mont_help, no Dev_moduli, no target
   proof module and no marshaled development image is linked or loaded.

   For each request job the parent forks ONE child (copy-on-write, fresh
   address space), closes inherited descriptors, runs the child in a fresh
   private scratch directory, loads the per-obligation native plugin with
   Dynlink in the child only, waits for the child to exit, purges the scratch
   directory, and verifies that its own HOL kernel state and sentinel were not
   modified.  The parent never loads a plugin and never accumulates task state.

   Requests are single jobs (handled sequentially) or explicit batches.  A
   batch validates every job before forking anything and runs at most
   --max-workers children concurrently (bounded further by the explicit
   memory budget and per-worker memory parameters).  Each child lowers its
   own RLIMIT_AS (soft and hard) to the per-worker budget before loading the
   plugin; children are still copy-on-write from the immutable parent and
   never share mutable task state.  Batch responses are emitted in submission
   order, independent of child completion order.

   The image manifest and every allowlisted image file are SHA-256 verified at
   startup against the hashes compiled into the generated meta module; a
   mismatch, extra file, prohibited file name/token, poisoned environment or
   non-fresh/non-0700 child directory is refused fail-closed. *)

external set_rlimit_as_mb : int -> unit = "tekmerion_set_rlimit_as_mb"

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

(* ------------------------------------------------------------------------- *)
(* Small utilities.                                                          *)
(* ------------------------------------------------------------------------- *)

let starts_with prefix s =
  let n = String.length prefix in
  String.length s >= n && String.sub s 0 n = prefix

let max_workers_hard_limit = 64
let max_batch_jobs = 128
let conn_fd_limit = 4096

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

let split_lines text =
  String.split_on_char '\n' text
  |> List.map (fun line ->
         let n = String.length line in
         if n > 0 && line.[n - 1] = '\r' then String.sub line 0 (n - 1)
         else line)

let fail_refused reason =
  Printf.eprintf "SEALED_CLEAN_SERVER_REFUSED reason=%s\n%!" reason;
  exit 3

let live_fds () =
  let names = Sys.readdir "/proc/self/fd" in
  let nums =
    List.filter_map
      (fun name ->
        match int_of_string_opt name with
        | None -> None
        | Some n ->
            (try
               ignore (Unix.stat ("/proc/self/fd/" ^ name));
               Some n
             with Unix.Unix_error _ -> None))
      (Array.to_list names)
  in
  List.sort compare nums

let fd_of_int (n : int) : Unix.file_descr = Obj.magic n

let close_fd_quiet fd =
  try Unix.close fd with Unix.Unix_error _ -> ()

let close_int_quiet n =
  try Unix.close (fd_of_int n) with Unix.Unix_error _ -> ()

let close_fds_above_two () =
  List.iter (fun fd -> if fd > 2 then close_int_quiet fd) (live_fds ())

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

let rec remove_tree path =
  let st = Unix.lstat path in
  if st.Unix.st_kind = Unix.S_DIR then begin
    Array.iter (fun name -> remove_tree (Filename.concat path name))
      (Sys.readdir path);
    Unix.rmdir path
  end else Unix.unlink path

let rec purge_contents dir =
  Array.iter (fun name -> remove_tree (Filename.concat dir name))
    (Sys.readdir dir)

(* ------------------------------------------------------------------------- *)
(* Startup policy and image verification.                                    *)
(* ------------------------------------------------------------------------- *)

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
  Printf.eprintf "SEALED_CLEAN_SERVER_IMAGE_OK manifest_sha256=%s freeze_digest=%s files=%d\n%!"
    got_manifest Sealed_clean_meta.freeze_digest (List.length allowed)

(* ------------------------------------------------------------------------- *)
(* Request validation and child handling.                                    *)
(* ------------------------------------------------------------------------- *)

let is_safe_id s =
  let n = String.length s in
  n > 0 && n <= 128
  && (let ok = ref true in
      String.iter
        (fun c ->
          if not ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                  || (c >= '0' && c <= '9') || c = '.' || c = '_' || c = '-')
          then ok := false)
        s;
      !ok)

let path_is_clean_abs p =
  starts_with "/" p
  && not (contains_substring "/../" p)
  && not (ends_with "/.." p)
  && not (contains_substring "/./" p)
  && not (contains_substring "\x00" p)

let path_under root path =
  let r = if ends_with "/" root then root else root ^ "/" in
  starts_with r path

let hol_state () =
  (List.length (Hol_lib.constants ()),
   List.length (Hol_lib.axioms ()),
   List.length (Hol_lib.definitions ()))

let max_address_space_bytes () =
  let ic = open_in "/proc/self/limits" in
  let rec scan () =
    match input_line ic with
    | exception End_of_file -> close_in_noerr ic; "unknown"
    | line ->
        if starts_with "Max address space" line then begin
          close_in_noerr ic;
          let fields =
            String.split_on_char ' ' line |> List.filter (fun s -> s <> "")
          in
          match fields with
          | _max :: _address :: _space :: value :: _ -> value
          | _ -> "unknown"
        end else scan ()
  in
  scan ()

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
      (* after comm: state ppid pgrp session ... *)
      match fields with
      | _state :: _ppid :: pgrp :: sid :: _ ->
          (int_of_string_opt pgrp |> Option.value ~default:0,
           int_of_string_opt sid |> Option.value ~default:0)
      | _ -> (0, 0)

let check_plugin_bytes data =
  let rec loop = function
    | [] -> `Ok
    | token :: rest ->
        if token <> "" && contains_substring token data then
          `Refuse ("prohibited-plugin-token:" ^ token)
        else loop rest
  in
  loop Sealed_clean_meta.prohibited_plugin_tokens

exception Refuse of string

type job = {
  j_index : int;
  j_id : string;
  j_plugin : string;
  j_plugin_sha : string;
  j_out : string;
  j_isolation : string;
  j_workdir : string;
  j_cleanup : bool;
}

type config = {
  image_dir : string;
  max_workers : int;
  memory_budget_mb : int;
  per_worker_memory_mb : int;
}

let base_keys =
  [ "id"; "arch"; "plugin"; "plugin_sha256"; "out"; "isolation";
    "workdir"; "cleanup" ]

let validate_job image_dir index req =
  let get key =
    match List.assoc_opt key req with Some v -> v | None -> ""
  in
  let require cond reason = if not cond then raise (Refuse reason) in
  try
    let id = get "id" in
    require (is_safe_id id) "bad-id";
    require (get "arch" = Sealed_clean_meta.arch) "arch-mismatch";
    let plugin = get "plugin" in
    let plugin_sha = get "plugin_sha256" in
    let out = get "out" in
    let isolation = get "isolation" in
    let workdir = get "workdir" in
    let cleanup = get "cleanup" in
    require (path_is_clean_abs plugin) "bad-plugin-path";
    require (ends_with ".cmxs" plugin) "plugin-not-cmxs";
    require (path_is_clean_abs out) "bad-out-path";
    require (path_is_clean_abs isolation) "bad-isolation-path";
    require (path_is_clean_abs workdir) "bad-workdir-path";
    require
      (not
         (path_under image_dir plugin || path_under image_dir out
          || path_under image_dir isolation || path_under image_dir workdir))
      "path-inside-frozen-image";
    require (Sys.file_exists plugin) "plugin-missing";
    let st = Unix.stat plugin in
    require (st.Unix.st_kind = Unix.S_REG) "plugin-not-regular";
    require (String.length plugin_sha = 64) "bad-plugin-sha256";
    let plugin_data = read_binary_file plugin in
    let got_sha = sha256_hex plugin_data in
    require (got_sha = plugin_sha) "plugin-sha256-mismatch";
    (match check_plugin_bytes plugin_data with
     | `Refuse r -> raise (Refuse r)
     | `Ok -> ());
    require (Sys.file_exists workdir) "workdir-missing";
    let wst = Unix.stat workdir in
    require (wst.Unix.st_kind = Unix.S_DIR) "workdir-not-directory";
    require (wst.Unix.st_uid = Unix.getuid ()) "workdir-wrong-owner";
    require (wst.Unix.st_perm land 0o777 = 0o700) "workdir-not-0700";
    require (Array.length (Sys.readdir workdir) = 0) "workdir-not-fresh";
    require (cleanup = "0" || cleanup = "1") "bad-cleanup-flag";
    let out_parent = Filename.dirname out in
    let iso_parent = Filename.dirname isolation in
    require (Sys.file_exists out_parent) "out-parent-missing";
    require (Sys.file_exists iso_parent) "isolation-parent-missing";
    `Ok
      {
        j_index = index;
        j_id = id;
        j_plugin = plugin;
        j_plugin_sha = plugin_sha;
        j_out = out;
        j_isolation = isolation;
        j_workdir = workdir;
        j_cleanup = cleanup = "1";
      }
  with Refuse reason -> `Refuse reason

let paths_conflict a b =
  a = b || path_under a b || path_under b a

let parse_request image_dir req =
  let require cond reason = if not cond then raise (Refuse reason) in
  try
    match List.assoc_opt "batch" req with
    | None ->
        List.iter
          (fun (k, _) ->
            if k = "batch_id" || k = "job_count" then
              raise (Refuse ("unexpected-batch-key:" ^ k)))
          req;
        (match validate_job image_dir (-1) req with
         | `Ok job -> `Single job
         | `Refuse reason -> `Refuse reason)
    | Some flag ->
        if flag <> "1" then `Refuse ("bad-batch-flag:" ^ flag)
        else begin
          List.iter
            (fun (k, _) ->
              if List.mem k base_keys then
                raise (Refuse ("batch-mixed-key:" ^ k)))
            req;
          let batch_id =
            match List.assoc_opt "batch_id" req with Some v -> v | None -> ""
          in
          require (is_safe_id batch_id) "bad-batch-id";
          let count_str =
            match List.assoc_opt "job_count" req with Some v -> v | None -> ""
          in
          let n =
            match int_of_string_opt count_str with
            | Some n -> n
            | None -> raise (Refuse "bad-job-count")
          in
          require (n >= 1 && n <= max_batch_jobs) "job-count-out-of-range";
          List.iter
            (fun (k, _) ->
              if starts_with "job." k then
                match String.split_on_char '.' k with
                | [ "job"; idx; _key ] ->
                    (match int_of_string_opt idx with
                     | Some i when i >= 0 && i < n -> ()
                     | _ -> raise (Refuse ("job-index-out-of-range:" ^ k)))
                | _ -> raise (Refuse ("bad-job-key:" ^ k)))
            req;
          let jobs =
            List.init n (fun i ->
                let prefix = Printf.sprintf "job.%d." i in
                let sub = List.filter_map
                    (fun (k, v) ->
                      if starts_with prefix k then
                        Some (
                          String.sub k (String.length prefix)
                            (String.length k - String.length prefix),
                          v)
                      else None)
                    req
                in
                List.iter
                  (fun k ->
                    if not (List.mem_assoc k sub) then
                      raise
                        (Refuse (Printf.sprintf "job-%d:missing-key:%s" i k)))
                  base_keys;
                match validate_job image_dir i sub with
                | `Ok job -> job
                | `Refuse reason ->
                    raise (Refuse (Printf.sprintf "job-%d:%s" i reason)))
          in
          let seen = Hashtbl.create n in
          List.iter
            (fun job ->
              if Hashtbl.mem seen job.j_id then
                raise (Refuse ("batch-duplicate-id:" ^ job.j_id));
              Hashtbl.add seen job.j_id ())
            jobs;
          let arr = Array.of_list jobs in
          for i = 0 to n - 1 do
            for j = i + 1 to n - 1 do
              let a = arr.(i) and b = arr.(j) in
              let pa = [ a.j_out; a.j_isolation; a.j_workdir ] in
              let pb = [ b.j_out; b.j_isolation; b.j_workdir ] in
              List.iter
                (fun x ->
                  List.iter
                    (fun y ->
                      if paths_conflict x y then raise (Refuse "batch-path-overlap"))
                    pb)
                pa
            done
          done;
          `Batch (batch_id, jobs)
        end
  with Refuse reason -> `Refuse reason

let write_all fd data =
  let len = String.length data in
  let rec loop off =
    if off < len then
      let n = Unix.write_substring fd data off (len - off) in
      if n > 0 then loop (off + n)
  in
  loop 0

let write_response fd text = write_all fd (text ^ "\n")

let is_known_key key =
  List.mem key base_keys
  || List.mem key [ "batch"; "batch_id"; "job_count" ]
  || match String.split_on_char '.' key with
     | [ "job"; idx; k ] ->
         int_of_string_opt idx <> None && List.mem k base_keys
     | _ -> false

let read_request_from_fd fd =
  let ic = Unix.in_channel_of_descr (Unix.dup fd) in
  let rec loop acc count =
    if count > conn_fd_limit then (`Error "too-many-lines", ic)
    else
      match input_line ic with
      | exception End_of_file -> (`Lines (List.rev acc), ic)
      | line ->
          let line =
            let n = String.length line in
            if n > 0 && line.[n - 1] = '\r' then String.sub line 0 (n - 1)
            else line
          in
          if line = "END" then (`Lines (List.rev acc), ic)
          else if line = "" then loop acc (count + 1)
          else
            match String.index_opt line '=' with
            | None -> (`Error "malformed-request-line", ic)
            | Some idx ->
                let key = String.sub line 0 idx in
                let value =
                  String.sub line (idx + 1) (String.length line - idx - 1)
                in
                if List.mem_assoc key acc then
                  (`Error ("duplicate-request-key:" ^ key), ic)
                else if not (is_known_key key) then
                  (`Error ("unknown-request-key:" ^ key), ic)
                else loop ((key, value) :: acc) (count + 1)
  in
  let res, ic = loop [] 0 in
  (res, ic)

let run_child config job =
  close_fds_above_two ();
  (try Unix.chdir job.j_workdir with Unix.Unix_error _ -> Unix._exit 9);
  (try set_rlimit_as_mb config.per_worker_memory_mb with exn ->
     Printf.eprintf "===FORK_CHILD_REFUSED=== rlimit:%s\n%!"
       (Printexc.to_string exn);
     flush_all ();
     Unix._exit 5);
  let fds_after_close = live_fds () in
  let out_fd =
    Unix.openfile job.j_out [ Unix.O_WRONLY; Unix.O_CREAT; Unix.O_TRUNC ] 0o600
  in
  Unix.dup2 out_fd Unix.stdout;
  Unix.dup2 out_fd Unix.stderr;
  Unix.close out_fd;
  let fds_at_work = live_fds () in
  let isolation_fd =
    Unix.openfile job.j_isolation [ Unix.O_WRONLY; Unix.O_CREAT; Unix.O_TRUNC ]
      0o600
  in
  let fd_list l = String.concat "," (List.map string_of_int l) in
  let pgid, sid = proc_pgrp_sid () in
  let rlimit_bytes = max_address_space_bytes () in
  let iso =
    Printf.sprintf
      "isolation_pid=%d\nisolation_ppid=%d\nisolation_pgid=%d\n\
isolation_sid=%d\nisolation_cwd=%s\nisolation_open_fds_after_close=%s\n\
isolation_open_fds_at_work=%s\nisolation_prohibited_env=none\n\
isolation_sentinel_seen=%d\nisolation_plugin_sha256=%s\n\
isolation_parent_sentinel_read=%d\nisolation_job_id=%s\n\
isolation_batch_index=%d\nisolation_rlimit_as_bytes=%s\n"
      (Unix.getpid ()) (Unix.getppid ()) pgid sid job.j_workdir
      (fd_list fds_after_close) (fd_list fds_at_work)
      !Sealed_clean_meta.sentinel job.j_plugin_sha !Sealed_clean_meta.sentinel
      job.j_id job.j_index rlimit_bytes
  in
  ignore (Unix.write_substring isolation_fd iso 0 (String.length iso));
  Unix.close isolation_fd;
  (* Re-verify the plugin bytes in the child before loading. *)
  let plugin_data = read_binary_file job.j_plugin in
  if sha256_hex plugin_data <> job.j_plugin_sha then begin
    Printf.eprintf "===FORK_CHILD_REFUSED=== plugin-sha256-mismatch\n%!";
    flush_all ();
    Unix._exit 5
  end;
  (match check_plugin_bytes plugin_data with
   | `Refuse reason ->
       Printf.eprintf "===FORK_CHILD_REFUSED=== %s\n%!" reason;
       flush_all ();
       Unix._exit 5
   | `Ok -> ());
  (try Dynlink.loadfile job.j_plugin with
   | Dynlink.Error e ->
       Printf.eprintf "===FORK_CHILD_EXCEPTION=== dynlink:%s\n%!"
         (Dynlink.error_message e);
       flush_all ();
       Unix._exit 4
   | exn ->
       Printf.eprintf "===FORK_CHILD_EXCEPTION=== %s\n%!"
         (Printexc.to_string exn);
       flush_all ();
       Unix._exit 4);
  Printf.eprintf "===FORK_CHILD_DONE===\n%!";
  flush_all ();
  Unix._exit 0

let status_rc = function
  | Unix.WEXITED n -> n
  | Unix.WSIGNALED n -> 128 + n
  | Unix.WSTOPPED n -> 200 + n

let complete_job job pid t0 status state_before sent_before =
  let const_before, ax_before, def_before = state_before in
  let rc = status_rc status in
  let t1 = Unix.gettimeofday () in
  if job.j_cleanup then purge_contents job.j_workdir;
  let const_after, ax_after, def_after = hol_state () in
  let sent_after = !Sealed_clean_meta.sentinel in
  let unchanged =
    const_before = const_after && ax_before = ax_after
    && def_before = def_after && sent_before = sent_after
  in
  let batch_field =
    if job.j_index >= 0 then Printf.sprintf "batch_index=%d " job.j_index
    else ""
  in
  Printf.sprintf
    "RESULT %sid=%s rc=%d child_pid=%d child_wall_s=%.6f \
child_start_epoch=%.6f child_end_epoch=%.6f parent_unchanged=%s \
constants_before=%d constants_after=%d axioms_before=%d axioms_after=%d \
definitions_before=%d definitions_after=%d sentinel_before=%d \
sentinel_after=%d scratch_purged=%s"
    batch_field job.j_id rc pid (t1 -. t0) t0 t1
    (if unchanged then "yes" else "no")
    const_before const_after ax_before ax_after def_before def_after sent_before
    sent_after (if job.j_cleanup then "yes" else "no")

let refuse_request client_fd reason =
  Printf.eprintf "SEALED_CLEAN_SERVER_REFUSED_REQUEST reason=%s\n%!" reason;
  write_response client_fd ("REFUSED reason=" ^ reason);
  close_fd_quiet client_fd

let handle_single config client_fd job =
  let state_before = hol_state () in
  let sent_before = !Sealed_clean_meta.sentinel in
  let t0 = Unix.gettimeofday () in
  match Unix.fork () with
  | 0 -> run_child config job
  | pid ->
      let _, status = Unix.waitpid [] pid in
      let resp = complete_job job pid t0 status state_before sent_before in
      Printf.eprintf "SEALED_CLEAN_PARENT %s\n%!" resp;
      write_response client_fd resp;
      close_fd_quiet client_fd

let handle_batch config client_fd batch_id jobs =
  let arr = Array.of_list jobs in
  let n = Array.length arr in
  let state_before = hol_state () in
  let sent_before = !Sealed_clean_meta.sentinel in
  let results = Array.make n None in
  let next = ref 0 in
  let active = ref [] in
  let max_active_seen = ref 0 in
  let completed = ref 0 in
  let rec launch () =
    while !next < n && List.length !active < config.max_workers do
      let idx = !next in
      let job = arr.(idx) in
      let t0 = Unix.gettimeofday () in
      match Unix.fork () with
      | 0 -> run_child config job
      | pid ->
          active := (idx, pid, t0) :: !active;
          incr next;
          let cur = List.length !active in
          if cur > !max_active_seen then max_active_seen := cur
    done
  in
  let remove_active pid =
    let rec loop acc = function
      | [] -> None
      | (idx, p, t0) :: rest when p = pid ->
          active := List.rev_append acc rest;
          Some (idx, t0)
      | x :: rest -> loop (x :: acc) rest
    in
    loop [] !active
  in
  let rec wait_any () =
    try Unix.waitpid [] (-1)
    with Unix.Unix_error (Unix.EINTR, _, _) -> wait_any ()
  in
  let rec reap_all () =
    if !active <> [] then begin
      let pid, status = wait_any () in
      match remove_active pid with
      | None -> reap_all ()
      | Some (idx, t0) ->
          let resp =
            complete_job arr.(idx) pid t0 status state_before sent_before
          in
          results.(idx) <- Some resp;
          incr completed;
          Printf.eprintf "SEALED_CLEAN_PARENT %s\n%!" resp;
          Printf.eprintf
            "SEALED_CLEAN_BATCH_PROGRESS batch_id=%s completed=%d total=%d \
max_workers=%d max_active=%d\n%!"
            batch_id !completed n config.max_workers !max_active_seen;
          launch ();
          reap_all ()
    end
  in
  launch ();
  reap_all ();
  write_response client_fd
    (Printf.sprintf
       "BATCH_BEGIN batch_id=%s job_count=%d max_workers=%d \
memory_budget_mb=%d per_worker_memory_mb=%d"
       batch_id n config.max_workers config.memory_budget_mb
       config.per_worker_memory_mb);
  Array.iter
    (function Some resp -> write_response client_fd resp | None -> ())
    results;
  write_response client_fd
    (Printf.sprintf
       "BATCH_END batch_id=%s job_count=%d completed=%d max_active=%d \
max_workers=%d memory_budget_mb=%d per_worker_memory_mb=%d"
       batch_id n !completed !max_active_seen config.max_workers
       config.memory_budget_mb config.per_worker_memory_mb);
  close_fd_quiet client_fd

let handle_request client_fd config =
  let parsed, ic = read_request_from_fd client_fd in
  close_in ic;
  match parsed with
  | `Error reason -> refuse_request client_fd reason
  | `Lines req ->
      (match parse_request config.image_dir req with
       | `Refuse reason -> refuse_request client_fd reason
       | `Single job -> handle_single config client_fd job
       | `Batch (batch_id, jobs) ->
           handle_batch config client_fd batch_id jobs)

let () =
  let args = Array.to_list Sys.argv |> List.tl in
  let rec parse image socket once arch max_workers budget per_worker rest =
    match rest with
    | [] -> (image, socket, once, arch, max_workers, budget, per_worker)
    | "--image" :: v :: tl ->
        parse (Some v) socket once arch max_workers budget per_worker tl
    | "--socket" :: v :: tl ->
        parse image (Some v) once arch max_workers budget per_worker tl
    | "--arch" :: v :: tl ->
        parse image socket once (Some v) max_workers budget per_worker tl
    | "--max-workers" :: v :: tl ->
        (match int_of_string_opt v with
         | Some n ->
             parse image socket once arch (Some n) budget per_worker tl
         | None -> fail_refused ("bad-max-workers:" ^ v))
    | "--memory-budget-mb" :: v :: tl ->
        (match int_of_string_opt v with
         | Some n -> parse image socket once arch max_workers (Some n) per_worker tl
         | None -> fail_refused ("bad-memory-budget-mb:" ^ v))
    | "--per-worker-memory-mb" :: v :: tl ->
        (match int_of_string_opt v with
         | Some n -> parse image socket once arch max_workers budget (Some n) tl
         | None -> fail_refused ("bad-per-worker-memory-mb:" ^ v))
    | "--once" :: tl ->
        parse image socket true arch max_workers budget per_worker tl
    | other :: _ -> fail_refused ("bad-argument:" ^ other)
  in
  let image, socket, once, arch, max_workers_opt, budget_opt, per_worker_opt =
    parse None None false None None None None args
  in
  let image_dir =
    match image with Some v -> v | None -> fail_refused "missing-image"
  in
  let socket_path =
    match socket with Some v -> v | None -> fail_refused "missing-socket"
  in
  (match arch with
   | Some a when a <> Sealed_clean_meta.arch ->
       fail_refused ("arch-mismatch:" ^ a)
   | _ -> ());
  let max_workers_req = Option.value ~default:1 max_workers_opt in
  if max_workers_req < 1 || max_workers_req > max_workers_hard_limit then
    fail_refused (Printf.sprintf "invalid-max-workers:%d" max_workers_req);
  let memory_budget_mb = Option.value ~default:16384 budget_opt in
  let per_worker_memory_mb = Option.value ~default:16384 per_worker_opt in
  if memory_budget_mb <= 0 then fail_refused "invalid-memory-budget-mb";
  if per_worker_memory_mb <= 0 then fail_refused "invalid-per-worker-memory-mb";
  let budget_max_workers = memory_budget_mb / per_worker_memory_mb in
  if budget_max_workers < 1 then fail_refused "worker-budget-zero";
  let effective_max_workers = min max_workers_req budget_max_workers in
  let config =
    {
      image_dir;
      max_workers = effective_max_workers;
      memory_budget_mb;
      per_worker_memory_mb;
    }
  in
  check_environment ();
  let inherited = List.filter (fun fd -> fd > 2) (live_fds ()) in
  let inherited_count = List.length inherited in
  List.iter close_int_quiet inherited;
  verify_image image_dir;
  if Sys.file_exists socket_path then begin
    let st = Unix.lstat socket_path in
    if st.Unix.st_kind = Unix.S_SOCK then Unix.unlink socket_path
    else fail_refused "socket-path-exists-not-socket"
  end;
  let listen_fd = Unix.socket Unix.PF_UNIX Unix.SOCK_STREAM 0 in
  Unix.bind listen_fd (Unix.ADDR_UNIX socket_path);
  Unix.chmod socket_path 0o600;
  Unix.listen listen_fd 16;
  Printf.eprintf
    "SEALED_CLEAN_SERVER_READY pid=%d arch=%s manifest_sha256=%s \
freeze_digest=%s module_init_end=%.6f main_start=%.6f inherited_fds_closed=%d \
max_workers=%d requested_max_workers=%d memory_budget_mb=%d \
per_worker_memory_mb=%d socket=%s\n%!"
    (Unix.getpid ()) Sealed_clean_meta.arch
    Sealed_clean_meta.expected_manifest_sha256 Sealed_clean_meta.freeze_digest
    Sealed_clean_probe.module_init_end (Unix.gettimeofday ()) inherited_count
    config.max_workers max_workers_req memory_budget_mb per_worker_memory_mb
    socket_path;
  let rec serve () =
    let client_fd, _ = Unix.accept listen_fd in
    handle_request client_fd config;
    if once then begin
      close_fd_quiet listen_fd;
      (try Unix.unlink socket_path with Unix.Unix_error _ -> ());
      exit 0
    end else serve ()
  in
  serve ()
