// Private synthetic Comba diagonal-major product (n=3).
// z[0..2n-1] = a*b; diagonal terms accumulated before carry export.

.text
.balign 4
.globl product_comba_arm_n3
.type product_comba_arm_n3, %function
product_comba_arm_n3:
mov x10, xzr
mov x11, xzr
mov x12, x10
mov x13, x11
mov x14, xzr
ldr x4, [x1]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
str x12, [x0]
mov x10, x13
mov x11, x14
mov x12, x10
mov x13, x11
mov x14, xzr
ldr x4, [x1]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
str x12, [x0, #0x8]
mov x10, x13
mov x11, x14
mov x12, x10
mov x13, x11
mov x14, xzr
ldr x4, [x1]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
str x12, [x0, #0x10]
mov x10, x13
mov x11, x14
mov x12, x10
mov x13, x11
mov x14, xzr
ldr x4, [x1, #0x8]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2, #0x8]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
str x12, [x0, #0x18]
mov x10, x13
mov x11, x14
mov x12, x10
mov x13, x11
mov x14, xzr
ldr x4, [x1, #0x10]
ldr x5, [x2, #0x10]
mul x6, x4, x5
umulh x7, x4, x5
adds x12, x12, x6
adcs x13, x13, x7
adc x14, x14, xzr
str x12, [x0, #0x20]
mov x10, x13
mov x11, x14
str x10, [x0, #0x28]
ret
.size product_comba_arm_n3, .-product_comba_arm_n3

.section .note.GNU-stack,"",%progbits
