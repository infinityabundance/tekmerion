// Private x86_64 development fixture (T11.138, step 6).
// Not a benchmark, reserve or protected target: a synthetic four-limb
// conditional-subtract slice whose restore mask is materialised by `sbb rax,rax`
// (the borrow-carry mask idiom), used only by local unit tests.
//
// ABI (System V): rdi = out, rsi = in (four 64-bit limbs).

.intel_syntax noprefix
.text
.balign 16
.globl t11_138_sbb_rr_mask
.type t11_138_sbb_rr_mask, @function
t11_138_sbb_rr_mask:
	endbr64
	mov	rdx, [rsi]
	sub	rdx, -1
	mov	rcx, [rsi+8]
	mov	r10d, 0xffffffff
	sbb	rcx, r10
	mov	r8, [rsi+16]
	sbb	r8, 0
	movabs	r11, 0xffffffff00000001
	mov	r9, [rsi+24]
	sbb	r9, r11
	sbb	rax, rax
	and	r10, rax
	and	r11, rax
	add	rdx, rax
	mov	[rdi], rdx
	adc	rcx, r10
	mov	[rdi+8], rcx
	adc	r8, 0
	mov	[rdi+16], r8
	adc	r9, r11
	mov	[rdi+24], r9
	ret
.size t11_138_sbb_rr_mask, .-t11_138_sbb_rr_mask
