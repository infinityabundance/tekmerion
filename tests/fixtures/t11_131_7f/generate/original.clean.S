        .intel_syntax noprefix
        .globl bignum_madd
        .type bignum_madd, %function
        .text
        .balign 32
bignum_madd:
        .cfi_startproc
        .byte 0xf3,0x0f,0x1e,0xfa
        push rbx ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset rbx, 0
        push rbp ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset rbp, 0
        push r12 ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset r12, 0
        push r13 ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset r13, 0
        push r14 ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset r14, 0
        push r15 ; .cfi_adjust_cfa_offset 8 ; .cfi_rel_offset r15, 0
        mov rbp, rdx
        xor rax, rax
        test rdi, rdi
        jz Lbignum_madd_end
        xor r14,r14
        xor r13,r13
        xor r10, r10
Lbignum_madd_outerloop:
        xor r15, r15
        inc r10
        mov rax, r10
        sub rax, r8
        cmovc rax, r15
        mov rbx, rbp
        cmp r10, rbp
        cmovc rbx, r10
        mov rdx, r10
        sub rdx, rbx
        sub rbx, rax
        jbe Lbignum_madd_innerend
        lea r12,[rcx+8*rax]
        lea r11,[r9+8*rdx-8]
Lbignum_madd_innerloop:
        mov rax, [r11+8*rbx]
        mul QWORD PTR [r12]
        add r12, 8
        add r13, rax
        adc r14, rdx
        adc r15, 0
        dec rbx
        jnz Lbignum_madd_innerloop
Lbignum_madd_innerend:
        add [rsi], r13
        adc r14, 0
        adc r15, 0
        mov r13, r14
        mov r14, r15
        add rsi, 8
        cmp r10, rdi
        jc Lbignum_madd_outerloop
        mov rax, r13
Lbignum_madd_end:
        pop r15 ; .cfi_adjust_cfa_offset -8 ; .cfi_restore r15
        pop r14 ; .cfi_adjust_cfa_offset -8 ; .cfi_restore r14
        pop r13 ; .cfi_adjust_cfa_offset -8 ; .cfi_restore r13
        pop r12 ; .cfi_adjust_cfa_offset -8 ; .cfi_restore r12
        pop rbp ; .cfi_adjust_cfa_offset -8 ; .cfi_restore rbp
        pop rbx ; .cfi_adjust_cfa_offset -8 ; .cfi_restore rbx
        ret ; .cfi_endproc
.size bignum_madd, .-bignum_madd
.section .note.GNU-stack,"",%progbits
