.text
.balign 4
.globl demo
.type demo, %function
demo:
	ldr	x3, [x2]
	mov	x20, xzr
	mul	x21, x3, x1
	umulh	x22, x3, x1
	adds	x21, x21, x20
	adc	x22, x22, x0
	mov	x20, x22
	str	x21, [x0]
	ret
.size demo, .-demo
