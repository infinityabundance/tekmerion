// Private synthetic interleaved product (n=3).
// Products are issued in a non-row/non-diagonal order and each term
// is immediately folded into the shared accumulator with carry export.

.text
.balign 4
.globl product_interleaved_arm_n3
.type product_interleaved_arm_n3, %function
product_interleaved_arm_n3:
mov x10, xzr
mov x11, xzr
mov x12, xzr
mov x13, xzr
mov x14, xzr
mov x15, xzr
ldr x4, [x1]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x10, x10, x6
adcs x11, x11, x7
adcs x12, x12, xzr
adcs x13, x13, xzr
adcs x14, x14, xzr
adcs x15, x15, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x14, x14, x6
adcs x15, x15, x7
ldr x4, [x1]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x11, x11, x6
adcs x12, x12, x7
adcs x13, x13, xzr
adcs x14, x14, xzr
adcs x15, x15, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x13, x13, x6
adcs x14, x14, x7
adcs x15, x15, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x11, x11, x6
adcs x12, x12, x7
adcs x13, x13, xzr
adcs x14, x14, xzr
adcs x15, x15, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x13, x13, x6
adcs x14, x14, x7
adcs x15, x15, xzr
ldr x4, [x1]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adcs x14, x14, xzr
adcs x15, x15, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adcs x14, x14, xzr
adcs x15, x15, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adcs x14, x14, xzr
adcs x15, x15, xzr
stp x10, x11, [x0]
stp x12, x13, [x0, #0x10]
stp x14, x15, [x0, #0x20]
ret
.size product_interleaved_arm_n3, .-product_interleaved_arm_n3

.section .note.GNU-stack,"",%progbits
