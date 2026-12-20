// Negative: unsupported mnemonic.

.text
.balign 4
.globl product_neg_unsupported
.type product_neg_unsupported, %function
product_neg_unsupported:
ldr x4, [x1]
frobnicate x4, x5
ret
