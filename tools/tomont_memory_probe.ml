(* ========================================================================= *)
(* tomont_memory_probe.ml -- measurement-only OCaml memory probe (T11.122.2/  *)
(* T11.123.1).                                                                *)
(*                                                                           *)
(* Compiled as an extra module into a throw-away share of the approved       *)
(* kernel-replay library.  It never changes a theorem and prints only        *)
(* aggregate metrics (no proof text, no answer text, no goal printing).      *)
(*                                                                           *)
(* Emitted lines:                                                            *)
(*   TEK_MEM <key=value fields...>                                           *)
(*   TEK_OBJ seq=... role=... idx=... hash=... tree/unique sizes ...         *)
(*                                                                           *)
(* Fields cover: OCaml GC live heap/capacity/cumulative allocation/GC counts, *)
(* optional full-major-GC live heap, RSS/HWM/VSZ/PSS, cgroup v2              *)
(* memory.current/memory.peak/memory.events, total and goal/assumption/      *)
(* hypothesis/theorem unique vs tree node counts and bytes, sharing ratio,    *)
(* max term depth, optional Memprof sampled attribution.                     *)
(*                                                                           *)
(* Full-GC policy (env TEK_MEM_PROBE_FULL_GC):                               *)
(*   off   -- never call Gc.stat (quick_stat only)                           *)
(*   all   -- call Gc.stat (full major collection) at every marker           *)
(*   auto  -- call Gc.stat at phase:/sim_step markers, coarse bridge stages, *)
(*            while live words <= TEK_MEM_PROBE_FULL_GC_MAX_MB (default 512) *)
(*            or when TEK_MEM_PROBE_FULL_GC_INTERVAL_S elapsed (default 30). *)
(* Gc.stat () is the OCaml 5 API that performs a full major collection and    *)
(* returns accurate live_words/live_blocks; the pre-GC quick_stat values are  *)
(* emitted alongside.                                                         *)
(* ========================================================================= *)

open Hol_lib

let word_bytes = Sys.word_size / 8

let getenv_opt name =
  try Some (Sys.getenv name) with Not_found -> None

let getenv_flag name =
  match getenv_opt name with
  | Some ("1" | "true" | "TRUE" | "yes" | "on") -> true
  | _ -> false

let getenv_float name default =
  match getenv_opt name with
  | None -> default
  | Some s -> (try float_of_string (String.trim s) with _ -> default)

let getenv_int name default =
  match getenv_opt name with
  | None -> default
  | Some s -> (try int_of_string (String.trim s) with _ -> default)

let getenv_string name default =
  match getenv_opt name with
  | None -> default
  | Some s -> String.lowercase_ascii (String.trim s)

let probe_enabled = not (getenv_flag "TEK_MEM_PROBE_DISABLE")
let term_budget = getenv_int "TEK_MEM_PROBE_MAX_NODES" 250000
let relation_top_n = getenv_int "TEK_MEM_PROBE_TOP_RELATIONS" 5
let object_emit_n = getenv_int "TEK_MEM_PROBE_OBJECTS" 0
let skip_decoded = getenv_flag "TEK_MEM_PROBE_SKIP_DECODED"
let full_gc_mode = getenv_string "TEK_MEM_PROBE_FULL_GC" "auto"
let full_gc_max_mb = getenv_int "TEK_MEM_PROBE_FULL_GC_MAX_MB" 512
let full_gc_max_words = (max 0 full_gc_max_mb * 1024 * 1024) / word_bytes
let full_gc_interval_s = getenv_float "TEK_MEM_PROBE_FULL_GC_INTERVAL_S" 30.0

let start_wall = Unix.gettimeofday ()
let last_full_gc_wall = ref 0.0
let full_gc_calls = ref 0

let coarse_bridge_labels =
  [
    "bridge:entry";
    "bridge:atoms";
    "bridge:propagated";
    "bridge:before_linear";
    "bridge:combined";
    "bridge:before_cert";
    "bridge:after_cert";
    "bridge:before_lt";
    "bridge:after_lt";
    "bridge:done";
  ]

(* ------------------------------------------------------------------------- *)
(* Safe readers for /proc and cgroup v2 files (never raise).                 *)
(* ------------------------------------------------------------------------- *)

let read_file_opt path =
  try
    let ic = open_in_bin path in
    let buf = Buffer.create 4096 in
    let tmp = Bytes.create 4096 in
    let rec loop () =
      let n = input ic tmp 0 4096 in
      if n > 0 then begin
        Buffer.add_subbytes buf tmp 0 n;
        loop ()
      end
    in
    loop ();
    close_in ic;
    Some (Buffer.contents buf)
  with _ -> None

let split_lines s = String.split_on_char '\n' s

let is_prefix prefix s =
  let n = String.length prefix in
  String.length s >= n && String.sub s 0 n = prefix

let parse_first_int s =
  let n = String.length s in
  let rec skip i =
    if i >= n then None
    else
      let c = s.[i] in
      if c >= '0' && c <= '9' then Some i
      else if c = '-' then Some i
      else skip (i + 1)
  in
  match skip 0 with
  | None -> None
  | Some i ->
      let rec scan j =
        if j < n && s.[j] >= '0' && s.[j] <= '9' then scan (j + 1) else j
      in
      let j = scan (if s.[i] = '-' then i + 1 else i) in
      if j <= i || (s.[i] = '-' && j = i + 1) then None
      else (try Some (int_of_string (String.sub s i (j - i))) with _ -> None)

let field_from_text text key =
  let rec loop = function
    | [] -> None
    | line :: rest ->
        if is_prefix key line then
          let rest_len = String.length line - String.length key in
          let value =
            if rest_len > 0 then String.sub line (String.length key) rest_len
            else ""
          in
          parse_first_int value
        else loop rest
  in
  loop (split_lines text)

let field_or text key default =
  match field_from_text text key with
  | Some v -> v
  | None -> default

let status_fields () =
  match read_file_opt "/proc/self/status" with
  | None -> (0, 0, 0, 0)
  | Some text ->
      ( field_or text "VmRSS:" 0,
        field_or text "VmHWM:" 0,
        field_or text "VmSize:" 0,
        field_or text "VmPeak:" 0 )

let pss_fields () =
  match read_file_opt "/proc/self/smaps_rollup" with
  | None -> (0, 0, 0, 0, 0)
  | Some text ->
      ( field_or text "Pss:" 0,
        field_or text "Pss_Anon:" 0,
        field_or text "Pss_File:" 0,
        field_or text "Rss:" 0,
        field_or text "Anonymous:" 0 )

let cgroup_path_opt () =
  match read_file_opt "/proc/self/cgroup" with
  | None -> None
  | Some text ->
      let rec find = function
        | [] -> None
        | line :: rest ->
            if is_prefix "0::" line then
              let n = String.length line in
              if n > 3 then Some (String.sub line 3 (n - 3)) else None
            else find rest
      in
      find (split_lines text)

let read_cg_file cgdir name =
  read_file_opt (Filename.concat cgdir name)

let cgroup_fields () =
  match cgroup_path_opt () with
  | None -> (-1, -1, -1, -1, -1, -1, -1)
  | Some rel ->
      let base = "/sys/fs/cgroup" in
      let dir =
        if rel = "/" then base
        else if is_prefix "/" rel then base ^ rel
        else base ^ "/" ^ rel
      in
      let int_of_file name =
        match read_cg_file dir name with
        | None -> -1
        | Some s -> (match parse_first_int s with Some v -> v | None -> -1)
      in
      let events =
        match read_cg_file dir "memory.events" with
        | None -> None
        | Some s -> Some s
      in
      let event name =
        match events with
        | None -> -1
        | Some s -> (
            let rec loop = function
              | [] -> -1
              | line :: rest ->
                  let parts =
                    List.filter (fun x -> x <> "")
                      (String.split_on_char ' ' (String.trim line))
                  in
                  (match parts with
                  | [ k; v ] when k = name -> (
                      try int_of_string v with _ -> -1)
                  | _ -> loop rest)
            in
            loop (split_lines s))
      in
      ( int_of_file "memory.current",
        int_of_file "memory.peak",
        int_of_file "memory.max",
        int_of_file "memory.swap.max",
        event "max",
        event "oom",
        event "oom_kill" )

(* ------------------------------------------------------------------------- *)
(* Term DAG statistics: physical sharing via a Hashtbl-like table keyed by   *)
(* physical equality and a shallow bounded hash.  Gc.minor promotes reachable *)
(* terms before the table is built so major-heap pointers remain stable       *)
(* during the traversal.  All statistics are structural/shape metrics only;   *)
(* no term text is printed.                                                   *)
(* ------------------------------------------------------------------------- *)

type node_info = {
  mutable kids : term list;
  mutable node_words : int;
  mutable tree_nodes : int;
  mutable tree_words : int;
  mutable height : int;
  mutable state : int; (* 0 = unvisited, 1 = visiting, 2 = done *)
  mutable stamp : int;
}

type term_table = {
  mutable buckets : (term * node_info) list array;
  mutable tsize : int;
}

let term_hash (t : term) =
  Hashtbl.hash_param 1 1 t land max_int

let make_term_table () =
  { buckets = Array.make 1024 []; tsize = 0 }

let term_table_size tbl = tbl.tsize

let term_table_bucket tbl tm =
  let n = Array.length tbl.buckets in
  if n = 0 then 0 else (term_hash tm) mod n

let term_table_mem tbl tm =
  let i = term_table_bucket tbl tm in
  List.exists (fun (k, _) -> k == tm) tbl.buckets.(i)

let term_table_find_opt tbl tm =
  let i = term_table_bucket tbl tm in
  let rec loop = function
    | [] -> None
    | (k, v) :: rest -> if k == tm then Some v else loop rest
  in
  loop tbl.buckets.(i)

let term_table_resize tbl =
  let n = Array.length tbl.buckets in
  let nb = Array.make (if n = 0 then 1024 else n * 2) [] in
  let nn = Array.length nb in
  for i = 0 to n - 1 do
    List.iter
      (fun (k, v) ->
        let j = (term_hash k) mod nn in
        nb.(j) <- (k, v) :: nb.(j))
      tbl.buckets.(i)
  done;
  tbl.buckets <- nb

let term_table_add tbl tm info =
  if tbl.tsize >= 2 * Array.length tbl.buckets then term_table_resize tbl;
  let i = term_table_bucket tbl tm in
  tbl.buckets.(i) <- (tm, info) :: tbl.buckets.(i);
  tbl.tsize <- tbl.tsize + 1

let term_table_iter f tbl =
  Array.iter (List.iter (fun (k, v) -> f k v)) tbl.buckets

let node_children tm =
  if is_comb tm then
    let f, x = dest_comb tm in
    [ f; x ]
  else if is_abs tm then
    let _, b = dest_abs tm in
    [ b ]
  else []

let node_block_words tm = 1 + Obj.size (Obj.repr tm)

type graph_stats = {
  gs_tbl : term_table;
  gs_unique_nodes : int;
  gs_total_nodes : int;
  gs_unique_words : int;
  gs_total_tree_words : int;
  gs_sharing_ratio : float;
  gs_sharing_savings : float;
  gs_byte_sharing_ratio : float;
  gs_byte_sharing_savings : float;
  gs_max_depth : int;
  gs_truncated : bool;
}

let empty_graph_stats () =
  {
    gs_tbl = make_term_table ();
    gs_unique_nodes = 0;
    gs_total_nodes = 0;
    gs_unique_words = 0;
    gs_total_tree_words = 0;
    gs_sharing_ratio = 0.0;
    gs_sharing_savings = 0.0;
    gs_byte_sharing_ratio = 0.0;
    gs_byte_sharing_savings = 0.0;
    gs_max_depth = 0;
    gs_truncated = false;
  }

let term_graph_stats ?(byte_limit = term_budget) roots =
  let truncated = ref false in
  let tbl = make_term_table () in
  (* First pass: discover unique nodes with a bounded stack. *)
  let stack = ref (List.rev roots) in
  while !stack <> [] && not !truncated do
    let tm = List.hd !stack in
    stack := List.tl !stack;
    if term_table_mem tbl tm then ()
    else begin
      if term_table_size tbl >= byte_limit then truncated := true
      else begin
        let kids = node_children tm in
        term_table_add tbl tm
          { kids; node_words = node_block_words tm; tree_nodes = 0;
            tree_words = 0; height = 0; state = 0; stamp = 0 };
        List.iter (fun k -> stack := k :: !stack) kids
      end
    end
  done;
  let unique_nodes = term_table_size tbl in
  let unique_words = ref 0 in
  term_table_iter (fun _ info -> unique_words := !unique_words + info.node_words) tbl;
  (* Second pass: DP for tree size, tree words, and height; explicit stack. *)
  let compute_from root =
    if term_table_mem tbl root then begin
      let work = ref [ (root, false) ] in
      while !work <> [] do
        let tm, expanded = List.hd !work in
        work := List.tl !work;
        match term_table_find_opt tbl tm with
        | None -> ()
        | Some info ->
            if expanded then begin
              if info.state <> 2 then begin
                let total = ref 1 in
                let totalw = ref info.node_words in
                let h = ref 1 in
                List.iter
                  (fun k ->
                    match term_table_find_opt tbl k with
                    | Some ki when ki.state = 2 ->
                        total := !total + ki.tree_nodes;
                        totalw := !totalw + ki.tree_words;
                        if ki.height + 1 > !h then h := ki.height + 1
                    | _ -> ())
                  info.kids;
                info.tree_nodes <- !total;
                info.tree_words <- !totalw;
                info.height <- !h;
                info.state <- 2
              end
            end
            else if info.state = 0 then begin
              info.state <- 1;
              work := (tm, true) :: !work;
              List.iter
                (fun k ->
                  match term_table_find_opt tbl k with
                  | Some ki when ki.state = 0 ->
                      work := (k, false) :: !work
                  | _ -> ())
                info.kids
            end
      done
    end
  in
  let total_nodes = ref 0 in
  let total_tree_words = ref 0 in
  let max_depth = ref 0 in
  List.iter
    (fun r ->
      compute_from r;
      match term_table_find_opt tbl r with
      | Some info ->
          total_nodes := !total_nodes + info.tree_nodes;
          total_tree_words := !total_tree_words + info.tree_words;
          if info.height > !max_depth then max_depth := info.height
      | None -> ())
    roots;
  let sharing_ratio =
    if unique_nodes = 0 then 0.0
    else float_of_int !total_nodes /. float_of_int unique_nodes
  in
  let savings =
    if !total_nodes = 0 then 0.0
    else 1.0 -. float_of_int unique_nodes /. float_of_int !total_nodes
  in
  let byte_sharing_ratio =
    if !unique_words = 0 then 0.0
    else float_of_int !total_tree_words /. float_of_int !unique_words
  in
  let byte_savings =
    if !total_tree_words = 0 then 0.0
    else 1.0 -. float_of_int !unique_words /. float_of_int !total_tree_words
  in
  {
    gs_tbl = tbl;
    gs_unique_nodes = unique_nodes;
    gs_total_nodes = !total_nodes;
    gs_unique_words = !unique_words;
    gs_total_tree_words = !total_tree_words;
    gs_sharing_ratio = sharing_ratio;
    gs_sharing_savings = savings;
    gs_byte_sharing_ratio = byte_sharing_ratio;
    gs_byte_sharing_savings = byte_savings;
    gs_max_depth = !max_depth;
    gs_truncated = !truncated;
  }

let root_tree_stats tbl root =
  match term_table_find_opt tbl root with
  | Some info -> (info.tree_nodes, info.tree_words, info.height)
  | None -> (0, 0, 0)

let roots_tree_stats tbl roots =
  List.fold_left
    (fun (tn, tw, d) root ->
      let n, w, h = root_tree_stats tbl root in
      (tn + n, tw + w, if h > d then h else d))
    (0, 0, 0) roots

let root_stamp_counter = ref 0

let roots_unique_stats tbl roots =
  incr root_stamp_counter;
  let st = !root_stamp_counter in
  let unique_nodes = ref 0 in
  let unique_words = ref 0 in
  let dep_edges = ref 0 in
  let stack = ref (List.rev roots) in
  while !stack <> [] do
    let tm = List.hd !stack in
    stack := List.tl !stack;
    match term_table_find_opt tbl tm with
    | None -> ()
    | Some info ->
        if info.stamp <> st then begin
          info.stamp <- st;
          incr unique_nodes;
          unique_words := !unique_words + info.node_words;
          dep_edges := !dep_edges + List.length info.kids;
          List.iter (fun k -> stack := k :: !stack) info.kids
        end
  done;
  (!unique_nodes, !unique_words, !dep_edges)

let root_unique_stats tbl root = roots_unique_stats tbl [ root ]

let term_id_hash tm =
  let h = Hashtbl.hash_param 12 256 tm in
  Printf.sprintf "%08x" (h land 0xffffffff)

let terms_id_hash roots =
  let h = Hashtbl.hash_param 12 256 roots in
  Printf.sprintf "%08x" (h land 0xffffffff)

(* ------------------------------------------------------------------------- *)
(* Memprof (optional; attribution by snapshot deltas at probes).             *)
(* ------------------------------------------------------------------------- *)

let memprof_requested = getenv_flag "TEK_MEMPROF"
let memprof_rate = getenv_float "TEK_MEMPROF_RATE" 0.0001
let memprof_started = ref false
let mp_samples = ref 0
let mp_words = ref 0
let mp_minor = ref 0
let mp_major = ref 0
let mp_promote = ref 0
let mp_normal = ref 0
let mp_other = ref 0
let mp_site_counts : (string, int) Hashtbl.t = Hashtbl.create 64
let mp_site_words : (string, int) Hashtbl.t = Hashtbl.create 64
let memprof_sites = getenv_flag "TEK_MEMPROF_SITES"

let mp_site_frames : (string, string) Hashtbl.t = Hashtbl.create 64

let mp_sanitize_token s =
  let b = Buffer.create (min 80 (String.length s)) in
  let limit = min 80 (String.length s) in
  for i = 0 to limit - 1 do
    let c = s.[i] in
    match c with
    | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | '.' | '_' | '-' | ':' ->
        Buffer.add_char b c
    | ' ' | '\t' -> Buffer.add_char b '_'
    | _ -> Buffer.add_char b '_'
  done;
  let out = Buffer.contents b in
  if out = "" then "unknown" else out

let mp_site_frame bt =
  try
    let s = Printexc.raw_backtrace_to_string bt in
    let line =
      match String.split_on_char '\n' s with
      | x :: _ -> x
      | [] -> "unknown"
    in
    mp_sanitize_token line
  with _ -> "unknown"

let mp_site_key bt =
  try
    let s = Printexc.raw_backtrace_to_string bt in
    let n = String.length s in
    let lim = if n > 4096 then 4096 else n in
    Printf.sprintf "%08x:%d" (Hashtbl.hash_param 16 64 (String.sub s 0 lim)) lim
  with _ -> "unknown"

let mp_record_alloc a =
  let n = a.Gc.Memprof.n_samples in
  let sz = a.Gc.Memprof.size in
  mp_samples := !mp_samples + n;
  mp_words := !mp_words + (n * sz);
  (match a.Gc.Memprof.source with
  | Gc.Memprof.Normal -> mp_normal := !mp_normal + n
  | _ -> mp_other := !mp_other + n);
  if memprof_sites then
    let key = mp_site_key a.Gc.Memprof.callstack in
    if not (Hashtbl.mem mp_site_frames key) then
      Hashtbl.replace mp_site_frames key (mp_site_frame a.Gc.Memprof.callstack);
    let c = try Hashtbl.find mp_site_counts key with Not_found -> 0 in
    Hashtbl.replace mp_site_counts key (c + n);
    let w = try Hashtbl.find mp_site_words key with Not_found -> 0 in
    Hashtbl.replace mp_site_words key (w + n * sz)

let maybe_start_memprof () =
  if memprof_requested && not !memprof_started then begin
    memprof_started := true;
    try
      let tracker =
        {
          Gc.Memprof.alloc_minor =
            (fun a ->
              incr mp_minor;
              mp_record_alloc a;
              Some ());
          alloc_major =
            (fun a ->
              incr mp_major;
              mp_record_alloc a;
              Some ());
          promote = (fun () -> incr mp_promote; Some ());
          dealloc_minor = (fun () -> ());
          dealloc_major = (fun () -> ());
        }
      in
      ignore
        (Gc.Memprof.start ~sampling_rate:memprof_rate ~callstack_size:8 tracker)
    with _ -> ()
  end

let mp_top_sites () =
  if not memprof_sites then "-"
  else
    let items =
      Hashtbl.fold (fun k v acc -> (v, k) :: acc) mp_site_counts []
    in
    let sorted = List.sort (fun (a, _) (b, _) -> compare b a) items in
    let rec take n xs =
      if n <= 0 then []
      else match xs with [] -> [] | x :: rest -> x :: take (n - 1) rest
    in
    String.concat ","
      (List.map
         (fun (v, k) ->
           let w = try Hashtbl.find mp_site_words k with Not_found -> 0 in
           let frame = try Hashtbl.find mp_site_frames k with Not_found -> "unknown" in
           Printf.sprintf "%s:%d:%d:%s" k v w frame)
         (take 5 sorted))

(* ------------------------------------------------------------------------- *)
(* Probe emission.                                                           *)
(* ------------------------------------------------------------------------- *)

let sanitize_label label =
  let b = Buffer.create (String.length label) in
  String.iter
    (fun c ->
      match c with
      | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | ':' | '.' | '_' | '-' ->
          Buffer.add_char b c
      | _ -> Buffer.add_char b '_')
    label;
  let s = Buffer.contents b in
  if s = "" then "unnamed" else s

let seq_counter = ref 0

let add_s b k v = Printf.bprintf b " %s=%s" k v
let add_i b k v = Printf.bprintf b " %s=%d" k v
let add_f b k v = Printf.bprintf b " %s=%.6f" k v
let add_f0 b k v = Printf.bprintf b " %s=%.0f" k v

let name_key name =
  if String.length name = 0 then "-"
  else
    let h = Hashtbl.hash_param 6 16 name in
    Printf.sprintf "r%08x" (h land 0xffffffff)

type rel_metrics = {
  rm_idx : int;
  rm_name_key : string;
  rm_hash : string;
  rm_concl : term;
  rm_rel_roots : term list;
  rm_tree_nodes : int;
  rm_tree_words : int;
  rm_depth : int;
  rm_concl_tree_nodes : int;
  rm_concl_tree_words : int;
  rm_concl_depth : int;
}

let take n xs =
  let rec go k acc = function
    | _ when k <= 0 -> List.rev acc
    | [] -> List.rev acc
    | x :: rest -> go (k - 1) (x :: acc) rest
  in
  go n [] xs

let want_full_gc label live_words =
  match full_gc_mode with
  | "off" | "0" | "false" -> false
  | "all" -> true
  | _ ->
      let phase_label =
        is_prefix "phase:" label || is_prefix "sim_step:" label
      in
      let coarse = List.mem label coarse_bridge_labels in
      let small = live_words <= full_gc_max_words in
      let overdue = Unix.gettimeofday () -. !last_full_gc_wall >= full_gc_interval_s in
      phase_label || coarse || small || overdue

let emit_line label ?(asl_count = 0) ?(hyp_count = 0) ?(thm_count = 0)
    ?(goals_count = 0) ?(roots = []) ?(goal = None) ?(asl = []) () =
  if probe_enabled then begin
    incr seq_counter;
    let seq = !seq_counter in
    let label = sanitize_label label in
    maybe_start_memprof ();
    let wall = Unix.gettimeofday () -. start_wall in
    let cpu = Sys.time () in
    let stq = Gc.quick_stat () in
    let minor_words, promoted_words, major_words = Gc.counters () in
    let alloc_words = minor_words +. major_words -. promoted_words in
    let alloc_bytes = int_of_float (alloc_words *. float_of_int word_bytes) in
    let rss, hwm, vmsize, vmpeak = status_fields () in
    let pss, pss_anon, pss_file, rss_rollup, anon_rollup = pss_fields () in
    let cg_cur, cg_peak, cg_max, cg_swap_max, cg_ev_max, cg_ev_oom,
        cg_ev_oom_kill =
      cgroup_fields ()
    in
    let gc_control = Gc.get () in
    let minor_heap_words = gc_control.Gc.minor_heap_size in
    let space_overhead = gc_control.Gc.space_overhead in
    let do_full = want_full_gc label stq.Gc.live_words in
    let full_ms, stf_opt =
      if do_full then begin
        try
          let t0 = Unix.gettimeofday () in
          let st = Gc.stat () in
          let t1 = Unix.gettimeofday () in
          last_full_gc_wall := t1;
          incr full_gc_calls;
          ((t1 -. t0) *. 1000.0, Some st)
        with _ -> (0.0, None)
      end
      else (0.0, None)
    in
    let term_metrics =
      if roots = [] then None
      else
        try
          ignore (Gc.minor ());
          Some (term_graph_stats roots)
        with _ -> None
    in
    let tbl =
      match term_metrics with
      | Some gs -> gs.gs_tbl
      | None -> make_term_table ()
    in
    let gs =
      match term_metrics with
      | Some gs -> gs
      | None -> empty_graph_stats ()
    in
    let valid_graph =
      match term_metrics with Some _ -> true | None -> false
    in
    let asl_count = max asl_count (List.length asl) in
    let hyp_count =
      max hyp_count
        (List.fold_left (fun n (_, th) -> n + List.length (hyp th)) 0 asl)
    in
    let thm_count = max thm_count asl_count in
    let goal_fields =
      match goal with
      | Some w when valid_graph ->
          let tn, tw, d = root_tree_stats tbl w in
          let un, uw, de = root_unique_stats tbl w in
          let ratio =
            if un = 0 then 0.0 else float_of_int tn /. float_of_int un
          in
          (tn, tw, d, un, uw, de, ratio, term_id_hash w)
      | _ -> (0, 0, 0, 0, 0, 0, 0.0, "-")
    in
    let g_tn, g_tw, g_d, g_un, g_uw, g_de, g_ratio, g_hash = goal_fields in
    let rels =
      if valid_graph then
        List.mapi
          (fun i (name, th) ->
            let c = concl th in
            let hyps = hyp th in
            let rel_roots = c :: hyps in
            let tn, tw, d = roots_tree_stats tbl rel_roots in
            let ctn, ctw, cd = root_tree_stats tbl c in
            {
              rm_idx = i;
              rm_name_key = name_key name;
              rm_hash = terms_id_hash rel_roots;
              rm_concl = c;
              rm_rel_roots = rel_roots;
              rm_tree_nodes = tn;
              rm_tree_words = tw;
              rm_depth = d;
              rm_concl_tree_nodes = ctn;
              rm_concl_tree_words = ctw;
              rm_concl_depth = cd;
            })
          asl
      else []
    in
    let asl_total_tree_nodes =
      List.fold_left (fun a rm -> a + rm.rm_tree_nodes) 0 rels
    in
    let asl_total_tree_words =
      List.fold_left (fun a rm -> a + rm.rm_tree_words) 0 rels
    in
    let asl_max =
      List.fold_left
        (fun acc rm ->
          match acc with
          | None -> Some rm
          | Some best ->
              if rm.rm_tree_nodes > best.rm_tree_nodes then Some rm else acc)
        None rels
    in
    let asl_max_concl =
      List.fold_left
        (fun acc rm ->
          match acc with
          | None -> Some rm
          | Some best ->
              if rm.rm_concl_tree_nodes > best.rm_concl_tree_nodes then
                Some rm
              else acc)
        None rels
    in
    let asl_max_fields =
      match asl_max with
      | Some rm ->
          let un, uw, de =
            if valid_graph then roots_unique_stats tbl rm.rm_rel_roots
            else (0, 0, 0)
          in
          (rm.rm_idx, rm.rm_hash, rm.rm_tree_nodes, rm.rm_tree_words,
           rm.rm_depth, un, uw, de)
      | None -> (-1, "-", 0, 0, 0, 0, 0, 0)
    in
    let am_idx, am_hash, am_tn, am_tw, am_d, am_un, am_uw, am_de =
      asl_max_fields
    in
    let max_concl_fields =
      match asl_max_concl with
      | Some rm ->
          let un, uw, de =
            if valid_graph then root_unique_stats tbl rm.rm_concl
            else (0, 0, 0)
          in
          (rm.rm_idx, rm.rm_hash, rm.rm_concl_tree_nodes,
           rm.rm_concl_tree_words, rm.rm_concl_depth, un, uw, de)
      | None -> (-1, "-", 0, 0, 0, 0, 0, 0)
    in
    let mc_idx, mc_hash, mc_tn, mc_tw, mc_d, mc_un, mc_uw, mc_de =
      max_concl_fields
    in
    let hyps_roots =
      if valid_graph then
        List.concat_map (fun (_, th) -> hyp th) asl
      else []
    in
    let h_tn, h_tw, h_d = roots_tree_stats tbl hyps_roots in
    let hyps_max =
      List.fold_left
        (fun acc root ->
          let n, w, d = root_tree_stats tbl root in
          match acc with
          | None -> Some (n, w, d)
          | Some (bn, bw, bd) ->
              if n > bn then Some (n, w, d) else Some (bn, bw, bd))
        None hyps_roots
    in
    let hmax_tn, hmax_tw, hmax_d =
      match hyps_max with Some x -> x | None -> (0, 0, 0)
    in
    let sorted_rels =
      List.sort
        (fun a b -> compare b.rm_tree_nodes a.rm_tree_nodes)
        rels
    in
    let need_top = max relation_top_n object_emit_n in
    let top_rels = take need_top sorted_rels in
    let top_with =
      List.map
        (fun rm ->
          let un, uw, de =
            if valid_graph then roots_unique_stats tbl rm.rm_rel_roots
            else (0, 0, 0)
          in
          (rm, un, uw, de))
        top_rels
    in
    let top_string =
      String.concat ","
        (List.map
           (fun (rm, un, uw, de) ->
             Printf.sprintf "%d:%s:%s:%d:%d:%d:%d:%d:%d"
               rm.rm_idx rm.rm_name_key rm.rm_hash rm.rm_tree_nodes
               (rm.rm_tree_words * word_bytes)
               un (uw * word_bytes) rm.rm_depth de)
           (take relation_top_n top_with))
    in
    let unique_node_bytes = gs.gs_unique_words * word_bytes in
    let tree_node_bytes = gs.gs_total_tree_words * word_bytes in
    let gc_live_bytes = stq.Gc.live_words * word_bytes in
    let term_live_ratio =
      if gc_live_bytes <= 0 then 0.0
      else float_of_int unique_node_bytes /. float_of_int gc_live_bytes
    in
    let b = Buffer.create 4096 in
    Buffer.add_string b "TEK_MEM";
    add_s b "label" label;
    add_i b "seq" seq;
    add_f b "wall_s" wall;
    add_f b "cpu_s" cpu;
    add_f0 b "gc_minor_words" minor_words;
    add_f0 b "gc_promoted_words" promoted_words;
    add_f0 b "gc_major_words" major_words;
    add_i b "gc_alloc_bytes" alloc_bytes;
    add_i b "gc_minor_collections" stq.Gc.minor_collections;
    add_i b "gc_major_collections" stq.Gc.major_collections;
    add_i b "gc_forced_major" stq.Gc.forced_major_collections;
    add_i b "gc_heap_words" stq.Gc.heap_words;
    add_i b "gc_live_words" stq.Gc.live_words;
    add_i b "gc_live_blocks" stq.Gc.live_blocks;
    add_i b "gc_top_heap_words" stq.Gc.top_heap_words;
    add_i b "gc_free_words" stq.Gc.free_words;
    add_i b "gc_fragments" stq.Gc.fragments;
    add_i b "gc_compactions" stq.Gc.compactions;
    add_i b "gc_minor_heap_words" minor_heap_words;
    add_i b "gc_space_overhead" space_overhead;
    add_i b "gc_full" (if do_full then 1 else 0);
    add_f b "gc_full_ms" full_ms;
    add_i b "gc_full_calls" !full_gc_calls;
    (match stf_opt with
    | Some st ->
        add_i b "gc_full_live_words" st.Gc.live_words;
        add_i b "gc_full_live_blocks" st.Gc.live_blocks;
        add_i b "gc_full_heap_words" st.Gc.heap_words;
        add_i b "gc_full_top_heap_words" st.Gc.top_heap_words;
        add_i b "gc_full_free_words" st.Gc.free_words;
        add_i b "gc_full_live_bytes" (st.Gc.live_words * word_bytes)
    | None ->
        add_i b "gc_full_live_words" (-1);
        add_i b "gc_full_live_blocks" (-1);
        add_i b "gc_full_heap_words" (-1);
        add_i b "gc_full_top_heap_words" (-1);
        add_i b "gc_full_free_words" (-1);
        add_i b "gc_full_live_bytes" (-1));
    add_i b "rss_kb" rss;
    add_i b "vmhwm_kb" hwm;
    add_i b "vmsize_kb" vmsize;
    add_i b "vmpeak_kb" vmpeak;
    add_i b "pss_kb" pss;
    add_i b "pss_anon_kb" pss_anon;
    add_i b "pss_file_kb" pss_file;
    add_i b "rss_rollup_kb" rss_rollup;
    add_i b "anon_rollup_kb" anon_rollup;
    add_i b "cg_current_bytes" cg_cur;
    add_i b "cg_peak_bytes" cg_peak;
    add_i b "cg_max_bytes" cg_max;
    add_i b "cg_swap_max_bytes" cg_swap_max;
    add_i b "cg_events_max" cg_ev_max;
    add_i b "cg_events_oom" cg_ev_oom;
    add_i b "cg_events_oom_kill" cg_ev_oom_kill;
    add_i b "asl_count" asl_count;
    add_i b "hyp_count" hyp_count;
    add_i b "thm_count" thm_count;
    add_i b "goals_count" goals_count;
    add_i b "roots" (List.length roots);
    add_i b "unique_nodes" gs.gs_unique_nodes;
    add_i b "total_nodes" gs.gs_total_nodes;
    add_i b "unique_node_bytes" unique_node_bytes;
    add_i b "tree_node_bytes" tree_node_bytes;
    add_f b "sharing_ratio" gs.gs_sharing_ratio;
    add_f b "sharing_savings" gs.gs_sharing_savings;
    add_f b "byte_sharing_ratio" gs.gs_byte_sharing_ratio;
    add_f b "byte_sharing_savings" gs.gs_byte_sharing_savings;
    add_i b "max_term_depth" gs.gs_max_depth;
    add_i b "truncated" (if gs.gs_truncated then 1 else 0);
    add_f b "amp" gs.gs_sharing_ratio;
    add_i b "goal_total_nodes" g_tn;
    add_i b "goal_tree_bytes" (g_tw * word_bytes);
    add_i b "goal_depth" g_d;
    add_i b "goal_unique_nodes" g_un;
    add_i b "goal_unique_bytes" (g_uw * word_bytes);
    add_i b "goal_dep_edges" g_de;
    add_f b "goal_sharing_ratio" g_ratio;
    add_s b "goal_hash" g_hash;
    add_i b "asl_total_tree_nodes" asl_total_tree_nodes;
    add_i b "asl_total_tree_bytes" (asl_total_tree_words * word_bytes);
    add_i b "asl_max_tree_nodes" am_tn;
    add_i b "asl_max_tree_bytes" (am_tw * word_bytes);
    add_i b "asl_max_depth" am_d;
    add_i b "asl_max_unique_nodes" am_un;
    add_i b "asl_max_unique_bytes" (am_uw * word_bytes);
    add_i b "asl_max_dep_edges" am_de;
    add_i b "asl_max_idx" am_idx;
    add_s b "asl_max_hash" am_hash;
    add_i b "largest_asl_term_tree_nodes" mc_tn;
    add_i b "largest_asl_term_tree_bytes" (mc_tw * word_bytes);
    add_i b "largest_asl_term_unique_nodes" mc_un;
    add_i b "largest_asl_term_unique_bytes" (mc_uw * word_bytes);
    add_i b "largest_asl_term_dep_edges" mc_de;
    add_i b "largest_asl_term_depth" mc_d;
    add_s b "largest_asl_term_hash" mc_hash;
    add_i b "thm_concl_total_tree_nodes" asl_total_tree_nodes;
    add_i b "thm_max_tree_nodes" am_tn;
    add_i b "thm_max_tree_bytes" (am_tw * word_bytes);
    add_i b "thm_max_unique_nodes" am_un;
    add_i b "thm_max_unique_bytes" (am_uw * word_bytes);
    add_i b "thm_max_depth" am_d;
    add_i b "thm_max_concl_tree_nodes" mc_tn;
    add_i b "thm_max_concl_tree_bytes" (mc_tw * word_bytes);
    add_i b "thm_max_concl_unique_nodes" mc_un;
    add_i b "thm_max_concl_unique_bytes" (mc_uw * word_bytes);
    add_i b "thm_max_concl_depth" mc_d;
    add_i b "hyps_total_tree_nodes" h_tn;
    add_i b "hyps_total_tree_bytes" (h_tw * word_bytes);
    add_i b "hyps_max_tree_nodes" hmax_tn;
    add_i b "hyps_max_tree_bytes" (hmax_tw * word_bytes);
    add_i b "hyps_max_depth" hmax_d;
    add_i b "gc_live_bytes" gc_live_bytes;
    add_i b "unaccounted_live_bytes" (gc_live_bytes - unique_node_bytes);
    add_f b "term_live_ratio" term_live_ratio;
    add_i b "mp_samples" !mp_samples;
    add_i b "mp_words" !mp_words;
    add_i b "mp_minor" !mp_minor;
    add_i b "mp_major" !mp_major;
    add_i b "mp_promote" !mp_promote;
    add_i b "mp_normal" !mp_normal;
    add_i b "mp_other" !mp_other;
    add_s b "mp_top_sites" (mp_top_sites ());
    add_s b "top_relations" top_string;
    Buffer.add_char b '\n';
    print_string (Buffer.contents b);
    if object_emit_n > 0 then begin
      let ob = Buffer.create 256 in
      let emit_obj role idx hash tn tw d un uw de =
        Buffer.clear ob;
        Printf.bprintf ob
          "TEK_OBJ seq=%d label=%s role=%s idx=%d hash=%s tree_nodes=%d tree_bytes=%d unique_nodes=%d unique_bytes=%d depth=%d dep_edges=%d\n"
          seq label role idx hash tn (tw * word_bytes) un (uw * word_bytes) d de;
        print_string (Buffer.contents ob)
      in
      (match goal with
      | Some _ when valid_graph ->
          emit_obj "goal" (-1) g_hash g_tn g_tw g_d g_un g_uw g_de
      | _ -> ());
      List.iteri
        (fun i (rm, un, uw, de) ->
          if i < object_emit_n then
            emit_obj "assumption" rm.rm_idx rm.rm_hash rm.rm_tree_nodes
              rm.rm_tree_words rm.rm_depth un uw de)
        top_with
    end;
    flush stdout
  end

let probe_goal label (asl, w) =
  let hyps = List.concat_map (fun (_, th) -> hyp th) asl in
  let concls = List.map (fun (_, th) -> concl th) asl in
  let roots = w :: concls @ hyps in
  emit_line label ~asl_count:(List.length asl) ~hyp_count:(List.length hyps)
    ~thm_count:(List.length asl) ~goals_count:1 ~roots ~goal:(Some w) ~asl ()

let mark_tac label : tactic =
  fun g ->
    if probe_enabled
       && not (skip_decoded && is_prefix "bridge:decoded:" (sanitize_label label))
    then probe_goal label g;
    ALL_TAC g

let stage_terms label roots = emit_line label ~roots ()

let stage label = emit_line label ()

let trace_enabled = getenv_flag "TEK_MEM_PROBE_TRACE"

let trace_stage label = if trace_enabled then emit_line label ()

let trace_terms label roots =
  if trace_enabled then emit_line label ~roots ()

let step_stride = max 1 (getenv_int "TEK_MEM_PROBE_STEP_STRIDE" 1)

let step_mark n aflag : tactic =
  if step_stride <= 1 || n = 1 || n mod step_stride = 0 then
    mark_tac
      (Printf.sprintf "sim_step:%d:%d" n (if aflag then 1 else 0))
  else ALL_TAC

let end_probe label (gs : goalstate) =
  match gs with
  | ((_, _), goals, _) -> (
      match goals with
      | [] -> emit_line label ~goals_count:0 ()
      | (asl, w) :: _ ->
          let hyps = List.concat_map (fun (_, th) -> hyp th) asl in
          let concls = List.map (fun (_, th) -> concl th) asl in
          let roots = w :: concls @ hyps in
          emit_line label ~asl_count:(List.length asl)
            ~hyp_count:(List.length hyps) ~thm_count:(List.length asl)
            ~goals_count:(List.length goals) ~roots ~goal:(Some w) ~asl ())

let wrap_tactic (tac : tactic) : tactic =
  fun g ->
    let gs = (mark_tac "phase:answer_start" THEN tac) g in
    end_probe "phase:answer_end" gs;
    gs
