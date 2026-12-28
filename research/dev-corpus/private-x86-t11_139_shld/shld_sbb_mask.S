// Private x86_64 development fixture (T11.139.20).
// Not a benchmark, reserve or protected target: a synthetic slide combining
// immediate `shld` double shifts with an `sbb r,r; not r` borrow mask.  Used
// only by local unit tests for the certified double-shift relation and its
// composition with the mask calculus.
//
// ABI (System V): rdi = out pointer, rsi = input pointer.

.intel_syntax noprefix
.text
.balign 16
.globl t11_139_shld_sbb_mask
.type t11_139_shld_sbb_mask, @function
t11_139_shld_sbb_mask:
	endbr64
	shld	r10, r9, 9
	shld	r9, r8, 1
	sbb	rcx, rcx
	not	rcx
	xor	rdx, rdx
	mov	[rdi], r10
	mov	[rdi+8], r9
	mov	[rdi+16], rcx
	ret
.size t11_139_shld_sbb_mask, .-t11_139_shld_sbb_mask
