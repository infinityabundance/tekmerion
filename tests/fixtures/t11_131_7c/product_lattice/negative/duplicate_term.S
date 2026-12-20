// Private synthetic schoolbook product (n=3, alloc=A, swap=False).
// z[0..2n-1] = a*b (full 2n-limb product) or structural negative variant.

.text
.balign 4
.globl product_neg_duplicate_term
.type product_neg_duplicate_term, %function
product_neg_duplicate_term:
mov x10, xzr
mov x11, xzr
mov x12, xzr
mov x13, xzr
mov x14, xzr
mov x15, xzr
ldr x5, [x2]
mov x8, xzr
ldr x4, [x1]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x10
adcs x7, x7, xzr
mov x10, x6
mov x8, x7
ldr x4, [x1, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x11
adcs x7, x7, xzr
mov x11, x6
mov x8, x7
ldr x4, [x1, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x12
adcs x7, x7, xzr
mov x12, x6
mov x8, x7
mov x13, x8
ldr x5, [x2, #0x8]
mov x8, xzr
ldr x4, [x1]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x11
adcs x7, x7, xzr
mov x11, x6
mov x8, x7
ldr x4, [x1, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x12
adcs x7, x7, xzr
mov x12, x6
mov x8, x7
ldr x4, [x1, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x13
adcs x7, x7, xzr
mov x13, x6
mov x8, x7
mov x14, x8
ldr x5, [x2, #0x10]
mov x8, xzr
ldr x4, [x1]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x12
adcs x7, x7, xzr
mov x12, x6
mov x8, x7
ldr x4, [x1, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x13
adcs x7, x7, xzr
mov x13, x6
mov x8, x7
ldr x4, [x1, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
mul x6, x4, x5
umulh x7, x4, x5
adds x6, x6, x8
adcs x7, x7, xzr
adds x6, x6, x14
adcs x7, x7, xzr
mov x14, x6
mov x8, x7
mov x15, x8
stp x10, x11, [x0]
stp x12, x13, [x0, #0x10]
stp x14, x15, [x0, #0x20]
ret
.size product_neg_duplicate_term, .-product_neg_duplicate_term

.section .note.GNU-stack,"",%progbits
