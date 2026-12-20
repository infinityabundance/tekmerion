#!/bin/sh
obj="$3"
base=$(basename "$obj" .o)
case "$base" in
  bignum_amontredc) cat <<'EOF'
0000000000000000 <bignum_amontredc>:
   0: mov %rdi, %rax
   3: add $0x1, %rax
   7: ret
EOF
    ;;
  bignum_cdiv) cat <<'EOF'
0000000000000000 <bignum_cdiv>:
   0: mov x1, #0
   8: add x1, x1, #1
   c: mov x2, #0
  10: add x2, x2, #1
  14: cmp x2, x1
  18: b.ne 0x10
  1c: cmp x1, #4
  20: b.ne 0x8
  24: ret
EOF
    ;;
  bignum_cdiv_exact) cat <<'EOF'
0000000000000000 <bignum_cdiv_exact>:
   0: mov x0, #0
   4: subs x0, x0, #1
   8: cbnz x0, 0x4
   c: ret
EOF
    ;;
  bignum_cmnegadd) cat <<'EOF'
0000000000000000 <bignum_cmnegadd>:
   0: call 10 <foo>
   5: call 20 <bar>
   a: ret
EOF
    ;;
  bignum_cmod) cat <<'EOF'
0000000000000000 <bignum_cmod>:
   0: mov %rdi, %rax
   3: add $0x1, %rax
   7: ret
EOF
    ;;
  bignum_divmod10) cat <<'EOF'
0000000000000000 <bignum_divmod10>:
   0: mov x1, #0
   8: add x1, x1, #1
   c: mov x2, #0
  10: add x2, x2, #1
  14: cmp x2, x1
  18: b.ne 0x10
  1c: cmp x1, #4
  20: b.ne 0x8
  24: ret
EOF
    ;;
  bignum_kmul_16_32) cat <<'EOF'
0000000000000000 <bignum_kmul_16_32>:
   0: mov x0, #0
   4: subs x0, x0, #1
   8: cbnz x0, 0x4
   c: ret
EOF
    ;;
  bignum_ksqr_16_32) cat <<'EOF'
0000000000000000 <bignum_ksqr_16_32>:
   0: call 10 <foo>
   5: call 20 <bar>
   a: ret
EOF
    ;;
  bignum_modexp) cat <<'EOF'
0000000000000000 <bignum_modexp>:
   0: mov x1, #0
   8: add x1, x1, #1
   c: mov x2, #0
  10: add x2, x2, #1
  14: cmp x2, x1
  18: b.ne 0x10
  1c: cmp x1, #4
  20: b.ne 0x8
  24: ret
EOF
    ;;
  bignum_montifier) cat <<'EOF'
0000000000000000 <bignum_montifier>:
   0: mov %rdi, %rax
   3: add $0x1, %rax
   7: ret
EOF
    ;;
  bignum_montredc) cat <<'EOF'
0000000000000000 <bignum_montredc>:
   0: call 10 <foo>
   5: call 20 <bar>
   a: ret
EOF
    ;;
  bignum_muladd10) cat <<'EOF'
0000000000000000 <bignum_muladd10>:
   0: mov x0, #0
   4: subs x0, x0, #1
   8: cbnz x0, 0x4
   c: ret
EOF
    ;;
  *) echo "unexpected $obj" >&2; exit 1 ;;
esac
