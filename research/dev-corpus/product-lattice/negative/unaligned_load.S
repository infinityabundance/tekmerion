// Negative: unaligned limb load.

.text
.balign 4
.globl product_neg_unaligned
.type product_neg_unaligned, %function
product_neg_unaligned:
ldr x4, [x1, #0x4]
ret
