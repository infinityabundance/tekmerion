// Private x86_64 incorrect-control fixture (T11.139.20).
// Not a benchmark, reserve or protected target: a synthetic `shld` whose
// shift count is the `cl` register, not an immediate.  The certified state
// calculus must refuse it fail-closed.

.intel_syntax noprefix
.text
.balign 16
.globl t11_139_shld_reg_count
.type t11_139_shld_reg_count, @function
t11_139_shld_reg_count:
	endbr64
	shld	r10, r9, cl
	ret
.size t11_139_shld_reg_count, .-t11_139_shld_reg_count
