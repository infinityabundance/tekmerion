// Private x86_64 development fixture (T11.139.39).
// Not a benchmark, reserve or protected target: a synthetic slide whose
// borrow mask is materialised by `sbb rcx,rcx` and complemented by `not rcx`
// immediately afterwards, then the carry is clobbered by a zeroing xor.  Used
// only by local unit tests for the compositional `sbb r,r; not r` order.
//
// ABI (System V): rdi = out pointer, rsi = input word.

.intel_syntax noprefix
.text
.balign 16
.globl t11_139_sbb_not_mask
.type t11_139_sbb_not_mask, @function
t11_139_sbb_not_mask:
	endbr64
	add	rdi, 1
	sbb	rcx, rcx
	not	rcx
	xor	rdx, rdx
	mov	[rdi], rcx
	ret
.size t11_139_sbb_not_mask, .-t11_139_sbb_not_mask
