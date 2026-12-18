// Private synthetic schoolbook product (n=3, alloc=B, swap=True).
// z[0..2n-1] = a*b (full 2n-limb product) or structural negative variant.

.text
.balign 4
.globl product_schoolbook_arm_n3_altreg
.type product_schoolbook_arm_n3_altreg, %function
product_schoolbook_arm_n3_altreg:
mov x16, xzr
mov x17, xzr
mov x18, xzr
mov x19, xzr
mov x20, xzr
mov x21, xzr
ldr x3, [x2]
mov x8, xzr
ldr x4, [x0]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x16
adcs x6, x6, xzr
mov x16, x5
mov x8, x6
ldr x4, [x0, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x17
adcs x6, x6, xzr
mov x17, x5
mov x8, x6
ldr x4, [x0, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x18
adcs x6, x6, xzr
mov x18, x5
mov x8, x6
mov x19, x8
ldr x3, [x2, #0x8]
mov x8, xzr
ldr x4, [x0]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x17
adcs x6, x6, xzr
mov x17, x5
mov x8, x6
ldr x4, [x0, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x18
adcs x6, x6, xzr
mov x18, x5
mov x8, x6
ldr x4, [x0, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x19
adcs x6, x6, xzr
mov x19, x5
mov x8, x6
mov x20, x8
ldr x3, [x2, #0x10]
mov x8, xzr
ldr x4, [x0]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x18
adcs x6, x6, xzr
mov x18, x5
mov x8, x6
ldr x4, [x0, #0x8]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x19
adcs x6, x6, xzr
mov x19, x5
mov x8, x6
ldr x4, [x0, #0x10]
mul x5, x3, x4
umulh x6, x3, x4
adds x5, x5, x8
adcs x6, x6, xzr
adds x5, x5, x20
adcs x6, x6, xzr
mov x20, x5
mov x8, x6
mov x21, x8
stp x16, x17, [x1]
stp x18, x19, [x1, #0x10]
stp x20, x21, [x1, #0x20]
ret
.size product_schoolbook_arm_n3_altreg, .-product_schoolbook_arm_n3_altreg

.section .note.GNU-stack,"",%progbits
