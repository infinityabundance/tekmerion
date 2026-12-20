// Negative fixture: input family loads skip limb 0 (indices 1,2).

.text
.balign 4
.globl product_neg_noncontiguous
.type product_neg_noncontiguous, %function
product_neg_noncontiguous:
ldr x4, [x1, #0x8]
ldr x6, [x2, #0x8]
ldr x5, [x1, #0x10]
ldr x7, [x2, #0x10]
mul x9, x4, x6
umulh x10, x4, x6
mul x11, x5, x7
umulh x12, x5, x7
stp x9, x10, [x0]
stp x11, x12, [x0, #0x10]
ret
.size product_neg_noncontiguous, .-product_neg_noncontiguous
