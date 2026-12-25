// Private x86_64 development fixture (T11.138, step 6).
// Not a benchmark, reserve or protected target: a synthetic dual-carry
// `mulx`/`adcx`/`adox` slice used only by local unit tests.
//
// ABI (System V): rdi = out, rsi = in, rcx = multiplicand (rdx is the implicit
// `mulx` multiplicand).

.intel_syntax noprefix
.text
.balign 16
.globl t11_138_mulx_adcx_adox
.type t11_138_mulx_adcx_adox, @function
t11_138_mulx_adcx_adox:
	endbr64
	mov	rdx, [rsi]
	mulx	r9, r8, rcx
	adcx	r9, r8
	adox	r10, r9
	mov	[rdi], r10
	mov	[rdi+8], r9
	ret
.size t11_138_mulx_adcx_adox, .-t11_138_mulx_adcx_adox
