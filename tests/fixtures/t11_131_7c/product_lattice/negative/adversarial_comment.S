// Negative/adversarial fixture: comment claims a full schoolbook
// product of a and b, but only one product pair is computed.

.text
.balign 4
.globl product_neg_comment_claims_product
.type product_neg_comment_claims_product, %function
product_neg_comment_claims_product:
ldr x4, [x1]
ldr x7, [x2]
ldr x5, [x1, #0x8]
ldr x8, [x2, #0x8]
ldr x6, [x1, #0x10]
ldr x9, [x2, #0x10]
mul x11, x4, x7
umulh x12, x4, x7
stp x11, x12, [x0]
ret
.size product_neg_comment_claims_product, .-product_neg_comment_claims_product
