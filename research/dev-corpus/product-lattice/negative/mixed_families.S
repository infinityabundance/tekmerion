// Negative fixture: products mix three input limb families.

.text
.balign 4
.globl product_neg_mixed_families
.type product_neg_mixed_families, %function
product_neg_mixed_families:
ldr x4, [x1]
ldr x5, [x2]
ldr x6, [x3]
mul x7, x4, x5
umulh x8, x4, x5
ldr x4, [x1, #0x8]
ldr x5, [x2, #0x8]
ldr x6, [x3, #0x8]
mul x7, x4, x5
umulh x8, x4, x5
ldr x4, [x1]
ldr x6, [x3]
mul x7, x4, x6
umulh x8, x4, x6
ret
.size product_neg_mixed_families, .-product_neg_mixed_families
