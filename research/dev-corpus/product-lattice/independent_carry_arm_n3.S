// Private synthetic independent-carry product (n=3).
// Each row computes a disjoint partial accumulator; rows are merged
// into the output only after the last product.

.text
.balign 4
.globl product_independent_carry_arm_n3
.type product_independent_carry_arm_n3, %function
product_independent_carry_arm_n3:
mov x9, xzr
mov x10, xzr
mov x11, xzr
mov x12, xzr
mov x13, xzr
mov x14, xzr
mov x15, xzr
mov x16, xzr
mov x17, xzr
mov x18, xzr
mov x19, xzr
mov x20, xzr
ldr x4, [x2]
mov x7, xzr
ldr x3, [x1]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x9
adcs x6, x6, xzr
mov x9, x5
mov x7, x6
ldr x3, [x1, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x10
adcs x6, x6, xzr
mov x10, x5
mov x7, x6
ldr x3, [x1, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x11
adcs x6, x6, xzr
mov x11, x5
mov x7, x6
mov x12, x7
ldr x4, [x2, #0x8]
mov x7, xzr
ldr x3, [x1]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x13
adcs x6, x6, xzr
mov x13, x5
mov x7, x6
ldr x3, [x1, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x14
adcs x6, x6, xzr
mov x14, x5
mov x7, x6
ldr x3, [x1, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x15
adcs x6, x6, xzr
mov x15, x5
mov x7, x6
mov x16, x7
ldr x4, [x2, #0x10]
mov x7, xzr
ldr x3, [x1]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x17
adcs x6, x6, xzr
mov x17, x5
mov x7, x6
ldr x3, [x1, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x18
adcs x6, x6, xzr
mov x18, x5
mov x7, x6
ldr x3, [x1, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x7
adcs x6, x6, xzr
adds x5, x5, x19
adcs x6, x6, xzr
mov x19, x5
mov x7, x6
mov x20, x7
mov x21, xzr
mov x22, xzr
mov x23, xzr
mov x24, xzr
mov x25, xzr
mov x26, xzr
adds x21, x21, x9
adcs x22, x22, x10
adcs x23, x23, x11
adcs x24, x24, x12
adcs x25, x25, xzr
adcs x26, x26, xzr
adds x22, x22, x13
adcs x23, x23, x14
adcs x24, x24, x15
adcs x25, x25, x16
adcs x26, x26, xzr
adds x23, x23, x17
adcs x24, x24, x18
adcs x25, x25, x19
adcs x26, x26, x20
stp x21, x22, [x0]
stp x23, x24, [x0, #0x10]
stp x25, x26, [x0, #0x20]
ret
.size product_independent_carry_arm_n3, .-product_independent_carry_arm_n3

.section .note.GNU-stack,"",%progbits
