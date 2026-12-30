(* Define the trimmed core program constant for the unopt product capture. *)
let tekmerion_mul_unopt_full_mc =
  define_from_elf "tekmerion_mul_unopt_full_mc"
    "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o";;
let bignum_montmul_p256_unopt_core_mc_def,
    bignum_montmul_p256_unopt_core_mc,
    BIGNUM_MONTMUL_P256_UNOPT_CORE_EXEC =
  mk_sublist_of_mc "bignum_montmul_p256_unopt_core_mc"
    tekmerion_mul_unopt_full_mc
    (`0`, `LENGTH tekmerion_mul_unopt_full_mc - 4`)
    (fst (ARM_MK_EXEC_RULE tekmerion_mul_unopt_full_mc));;
