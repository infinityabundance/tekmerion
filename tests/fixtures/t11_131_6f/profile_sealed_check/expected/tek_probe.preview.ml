(* Profiling-only probe extra module (T11.116.2).
   No theorem, proof text, or preloaded-image data.  It timestamps the end of
   module initialization (after the real kernel-replay helper library) and
   wraps define_from_elf / ARM_MK_EXEC_RULE with wall-clock timers. *)

let () =
  Printf.eprintf "TIMED_HOL module_init_end %.6f\n%!" (Unix.gettimeofday ())

let define_from_elf name file =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.define_from_elf name file in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL define_from_elf %.6f %.6f\n%!" t1 (t1 -. t0);
  r

let ARM_MK_EXEC_RULE th0 =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.ARM_MK_EXEC_RULE th0 in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL arm_mk_exec_rule %.6f %.6f\n%!" t1 (t1 -. t0);
  r
