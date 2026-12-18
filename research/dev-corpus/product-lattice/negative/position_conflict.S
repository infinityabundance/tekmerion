// Negative: hi product word accumulated at the lo position.

.text
.balign 4
.globl product_neg_position_conflict
.type product_neg_position_conflict, %function
product_neg_position_conflict:
ldr x4, [x1]
ldr x5, [x2]
mul x6, x4, x5
umulh x7, x4, x5
mov x10, xzr
adds x10, x10, x6
adds x10, x10, x7
str x10, [x0]
ret
