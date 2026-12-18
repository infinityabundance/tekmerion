// Negative: mul with missing operand.

.text
.balign 4
.globl product_neg_malformed
.type product_neg_malformed, %function
product_neg_malformed:
ldr x4, [x1]
ldr x5, [x2]
mul x6, x4
ret
