// Private synthetic x86_64 schoolbook product (n=3).
// z[0..2n-1] = a*b (full 2n-limb product), System V pointers.

.intel_syntax noprefix
.text
.balign 16
.globl product_schoolbook_x86_n3
.type product_schoolbook_x86_n3, @function
product_schoolbook_x86_n3:
endbr64
mov r10, 0
mov r11, 0
mov r12, 0
mov r13, 0
mov r14, 0
mov r15, 0
mov r8, [rcx]
mov r9, 0
mov rax, [rsi]
mul r8
add rax, r9
adc rdx, 0
add rax, r10
adc rdx, 0
mov r10, rax
mov r9, rdx
mov rax, [rsi+8]
mul r8
add rax, r9
adc rdx, 0
add rax, r11
adc rdx, 0
mov r11, rax
mov r9, rdx
mov rax, [rsi+16]
mul r8
add rax, r9
adc rdx, 0
add rax, r12
adc rdx, 0
mov r12, rax
mov r9, rdx
mov r13, r9
mov r8, [rcx+8]
mov r9, 0
mov rax, [rsi]
mul r8
add rax, r9
adc rdx, 0
add rax, r11
adc rdx, 0
mov r11, rax
mov r9, rdx
mov rax, [rsi+8]
mul r8
add rax, r9
adc rdx, 0
add rax, r12
adc rdx, 0
mov r12, rax
mov r9, rdx
mov rax, [rsi+16]
mul r8
add rax, r9
adc rdx, 0
add rax, r13
adc rdx, 0
mov r13, rax
mov r9, rdx
mov r14, r9
mov r8, [rcx+16]
mov r9, 0
mov rax, [rsi]
mul r8
add rax, r9
adc rdx, 0
add rax, r12
adc rdx, 0
mov r12, rax
mov r9, rdx
mov rax, [rsi+8]
mul r8
add rax, r9
adc rdx, 0
add rax, r13
adc rdx, 0
mov r13, rax
mov r9, rdx
mov rax, [rsi+16]
mul r8
add rax, r9
adc rdx, 0
add rax, r14
adc rdx, 0
mov r14, rax
mov r9, rdx
mov r15, r9
mov [rdi], r10
mov [rdi+8], r11
mov [rdi+16], r12
mov [rdi+24], r13
mov [rdi+32], r14
mov [rdi+40], r15
ret
.size product_schoolbook_x86_n3, .-product_schoolbook_x86_n3

.section .note.GNU-stack,"",@progbits
