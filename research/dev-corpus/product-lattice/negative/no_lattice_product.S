// Negative: constant multiplier, no limb-limb product.

.text
.balign 4
.globl product_neg_constant_mult
.type product_neg_constant_mult, %function
product_neg_constant_mult:
ldr x4, [x1]
ldr x5, [x1, #0x8]
ldr x6, [x1, #0x10]
mov x7, #0x3
mul x8, x4, x7
umulh x9, x4, x7
mul x8, x5, x7
umulh x9, x5, x7
mul x8, x6, x7
umulh x9, x6, x7
ret
