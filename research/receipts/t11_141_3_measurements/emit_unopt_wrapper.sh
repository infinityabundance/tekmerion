#!/bin/bash
# Explicit-object emit wrapper for the authoritative capture driver.
# Translates the driver's `emit --task T --mode M --out F` into the same
# production emitter with the public unopt query/object/theorem and --develop.
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
task="" mode="answer" out=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="$2"; shift 2;;
    --mode) mode="$2"; shift 2;;
    --out) out="$2"; shift 2;;
    *) shift;;
  esac
done
case "$task" in
  arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT)
    obj="$ROOT/.bench/s2n-bignum/arm/p256/unopt/bignum_montsqr_p256_base.o"
    query="$ROOT/.bench/xcii712/classification/queries/arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT.txt"
    thm="BIGNUM_MONTSQR_P256_UNOPT_CORRECT"
    ;;
  arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT)
    obj="$ROOT/.bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o"
    query="$ROOT/.bench/xcii712/classification/queries/arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT.txt"
    thm="BIGNUM_MONTMUL_P256_UNOPT_CORRECT"
    ;;
  *) echo "emit_unopt_wrapper: unknown task $task" >&2; exit 2;;
esac
export TEKMERION_SIM_BACKEND=upstream
exec "$ROOT/target/debug/emit" \
  --task "$task" --query "$query" --object "$obj" --theorem "$thm" \
  --dev-object-root "$ROOT/.bench/s2n-bignum/arm/p256/unopt" \
  --develop --mode "$mode" --out "$out"
