#!/usr/bin/env bash
# Re-emit the seven construction answers/tactics on the final frozen release
# emitters (read-only on tracked inputs; writes only to the given scratch dir).
# Usage: seven_reemit.sh <outdir> <cap>
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
OUT="$1"
CAP="$2"
LOG="$OUT/seven_reemit.out"
mkdir -p "$OUT"
: > "$LOG"
echo "=== free -g before ===" >> "$LOG"
free -g >> "$LOG" 2>&1
echo "=== cap=$CAP ===" >> "$LOG"

echo "=== 1 arm.bignum_tomont_p384 (emit, answer) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --mode answer --out $OUT/tomont_p384.answer --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --mode answer --out "$OUT/tomont_p384.answer" --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 2 x86.bignum_tomont_p384_alt (emit_x86, answer/tactic) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit_x86 --task x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT --mode answer --out $OUT/p384_alt.tactic" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit_x86 --task x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT --mode answer --out "$OUT/p384_alt.tactic" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 3 x86.bignum_tomont_p256_alt (emit_x86, answer/tactic) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit_x86 --task x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT --mode answer --out $OUT/p256_alt.tactic" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit_x86 --task x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT --mode answer --out "$OUT/p256_alt.tactic" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 4 x86.bignum_tomont_p256 (emit_x86, answer/tactic) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit_x86 --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer --out $OUT/p256.tactic" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit_x86 --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer --out "$OUT/p256.tactic" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 5 dev_real_p384 (emit, answer) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --theorem P_TOMONT_REAL_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out $OUT/dev_real_p384.answer" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --theorem P_TOMONT_REAL_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out "$OUT/dev_real_p384.answer" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 6 x86_p384 (emit_x86, answer) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit_x86 --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o --theorem P_TOMONT_REAL_X86_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out $OUT/x86_p384.answer" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit_x86 --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o --theorem P_TOMONT_REAL_X86_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out "$OUT/x86_p384.answer" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== 7 p521 (emit, answer) ===" >> "$LOG"
echo "tools/cap.sh --timeout 120 $CAP -- target/release/emit --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --theorem P_TOMONT_REAL_P521_CORRECT --dev-object-root research/dev-corpus/tomont-real --out $OUT/p521.answer" >> "$LOG"
tools/cap.sh --timeout 120 "$CAP" -- target/release/emit --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --theorem P_TOMONT_REAL_P521_CORRECT --dev-object-root research/dev-corpus/tomont-real --out "$OUT/p521.answer" >> "$LOG" 2>&1
echo "rc=$?" >> "$LOG"

echo "=== sizes and sha256 ===" >> "$LOG"
for f in tomont_p384.answer p384_alt.tactic p256_alt.tactic p256.tactic dev_real_p384.answer x86_p384.answer p521.answer; do
  if [ -f "$OUT/$f" ]; then
    sz=$(wc -c < "$OUT/$f")
    sh=$(sha256sum "$OUT/$f" | cut -d' ' -f1)
    printf '%s\t%s\t%s\n' "$f" "$sz" "$sh" >> "$LOG"
  else
    printf '%s\tMISSING\t-\n' "$f" >> "$LOG"
  fi
done
cat "$LOG"
