// Private x86_64 development fixture (T11.138, step 6).
// Not a benchmark, reserve or protected target: a synthetic `shld` carry-fold
// / shift-doubling slice used only by local unit tests.
//
// ABI (System V): rdi = out, rsi = in, rdx = compare base, rcx = low word.

.intel_syntax noprefix
.text
.balign 16
.globl t11_138_shld_fold
.type t11_138_shld_fold, @function
t11_138_shld_fold:
	endbr64
	mov	rax, [rsi+0x18]
	mov	r8, [rsi+0x10]
	mov	r9, [rsi+0x8]
	mov	rcx, [rsi]
	shld	r10, r9, 1
	shld	r9, r8, 1
	shld	r8, rcx, 1
	shl	rcx, 1
	cmp	rax, rcx
	adc	rdx, 0
	cmove	rax, rdx
	mov	[rdi], rcx
	mov	[rdi+0x8], r8
	mov	[rdi+0x10], r9
	mov	[rdi+0x18], r10
	ret
.size t11_138_shld_fold, .-t11_138_shld_fold
