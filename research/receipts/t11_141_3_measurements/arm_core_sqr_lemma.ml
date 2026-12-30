(* Define the trimmed core program constant for the unopt square capture.
   The core value theorem is bound under the core constant's own name so the
   emitted tactic can normalize `LENGTH bignum_montsqr_p256_unopt_core_mc`
   exactly as the benchmark setup binds the value theorem from
   `mk_sublist_of_mc`. *)
let tekmerion_sqr_unopt_full_mc =
  define_from_elf "tekmerion_sqr_unopt_full_mc"
    "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/unopt/bignum_montsqr_p256_base.o";;
let bignum_montsqr_p256_unopt_core_mc_def,
    bignum_montsqr_p256_unopt_core_mc,
    BIGNUM_MONTSQR_P256_UNOPT_CORE_EXEC =
  mk_sublist_of_mc "bignum_montsqr_p256_unopt_core_mc"
    tekmerion_sqr_unopt_full_mc
    (`0`, `LENGTH tekmerion_sqr_unopt_full_mc - 4`)
    (fst (ARM_MK_EXEC_RULE tekmerion_sqr_unopt_full_mc));;
