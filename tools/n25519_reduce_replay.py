#!/usr/bin/env python3
"""Faithful word-level simulation of the bignum_madd_n25519 reduction sequence.

No proof file is read.  The instruction sequence and constants are taken from
`objdump -d .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o` (and the
matching `.S`, which is implementation source, not a proof).  This only checks
*which arithmetic function* the macro computes, so the residual can be stated
exactly; it is not part of the trusted path.

Modulus: n_25519 = 2^252 + 27742317777372353535851937790883648493
        limb0 = 0x5812631a5cf5d3ed
        limb1 = 0x14def9dea2f79cd6
        limb2 = 0
        limb3 = 0x1000000000000000
"""
import random

M64 = (1 << 64) - 1

N = (1 << 252) + 27742317777372353535851937790883648493
N0 = 0x5812631a5cf5d3ed
N1 = 0x14def9dea2f79cd6
N2 = 0
N3 = 0x1000000000000000
assert N == N0 + (N1 << 64) + (N2 << 128) + (N3 << 192)


def mul64(a, b):
    p = (a & M64) * (b & M64)
    return p & M64, p >> 64  # rax, rdx


def reduce0(m3, m2, m1, m0):
    """reduce0(m3,m2,m1,m0): 4-limb m -> m mod N in the same 4 words."""
    rbx = m3 >> 60            # mov rbx,m3; shr rbx,60
    m3 = m3 & ((1 << 60) - 1)  # shl m3,4; shr m3,4  (clear HIGH 4 bits)
    # rax:rdx = q*N0 ; rdx_hi -> rcx, then += q*N1
    rax, rdx = mul64(rbx, N0)
    rbp, rcx = rax, rdx
    rax, rdx = mul64(rbx, N1)
    rcx = (rcx + rax) & M64
    rdx = (rdx + (1 if rcx < rax else 0)) & M64  # adc 0
    # subtract (rbp,rcx,rdx,0) from (m0,m1,m2,m3); borrow mask in rbx
    acc = m0 - rbp
    borrow = 1 if acc < 0 else 0
    m0 = acc & M64
    acc = m1 - rcx - borrow
    borrow = 1 if acc < 0 else 0
    m1 = acc & M64
    acc = m2 - rdx - borrow
    borrow = 1 if acc < 0 else 0
    m2 = acc & M64
    acc = m3 - 0 - borrow
    borrow = 1 if acc < 0 else 0
    m3 = acc & M64
    mask = M64 if borrow else 0
    # conditional add back N
    rax = N0 & mask
    rdx = N1 & mask
    rbx = 0x1000000000000000 & rax   # top of N (N3) via the bit-60 test
    acc = m0 + rax
    carry = acc >> 64
    m0 = acc & M64
    acc = m1 + rdx + carry
    carry = acc >> 64
    m1 = acc & M64
    acc = m2 + 0 + carry
    carry = acc >> 64
    m2 = acc & M64
    m3 = (m3 + rbx + carry) & M64
    return m3, m2, m1, m0


def reduce(m4, m3, m2, m1, m0):
    """reduce(m4,m3,m2,m1,m0): 5-limb m -> m mod N in (m3,m2,m1,m0)."""
    # mov rbx,m4 ; shld rbx,m3,4
    rbx = ((m4 << 4) | (m3 >> 60)) & M64
    m4 = m4 >> 60
    rbx = (rbx - m4) & M64
    # shl m3,4 ; shrd m3,m4,4
    m3 = ((m3 << 4) & M64) >> 4
    m3 = (m3 | (m4 << 60)) & M64
    # rbp,rcx,rdx = rbx * (N1:N0)
    rax, rdx = mul64(rbx, N0)
    rbp, rcx = rax, rdx
    rax, rdx = mul64(rbx, N1)
    rcx = (rcx + rax) & M64
    rdx = (rdx + (1 if rcx < rax else 0)) & M64
    # subtract (rbp,rcx,rdx,0) from (m0,m1,m2,m3)
    acc = m0 - rbp
    borrow = 1 if acc < 0 else 0
    m0 = acc & M64
    acc = m1 - rcx - borrow
    borrow = 1 if acc < 0 else 0
    m1 = acc & M64
    acc = m2 - rdx - borrow
    borrow = 1 if acc < 0 else 0
    m2 = acc & M64
    acc = m3 - 0 - borrow
    borrow = 1 if acc < 0 else 0
    m3 = acc & M64
    mask = M64 if borrow else 0
    rax = N0 & mask
    rdx = N1 & mask
    rbx = 0x1000000000000000 & rax
    acc = m0 + rax
    carry = acc >> 64
    m0 = acc & M64
    acc = m1 + rdx + carry
    carry = acc >> 64
    m1 = acc & M64
    acc = m2 + 0 + carry
    carry = acc >> 64
    m2 = acc & M64
    m3 = (m3 + rbx + carry) & M64
    return m3, m2, m1, m0


def fold(value8):
    """Apply the object's reduction sequence to an 8-limb value (r15..r8)."""
    # `value8` is little-endian: limb0 first (= r8), limb7 last (= r15).
    r8, r9, r10, r11, r12, r13, r14, r15 = value8
    r15, r14, r13, r12 = reduce0(r15, r14, r13, r12)
    r14, r13, r12, r11 = reduce(r15, r14, r13, r12, r11)
    r13, r12, r11, r10 = reduce(r14, r13, r12, r11, r10)
    r12, r11, r10, r9 = reduce(r13, r12, r11, r10, r9)
    r11, r10, r9, r8 = reduce(r12, r11, r10, r9, r8)
    # Return in little-endian limb order (limb0 first) for `to_num`.
    return r8, r9, r10, r11


def to_num(limbs):
    return sum((v & M64) << (64 * i) for i, v in enumerate(limbs))


def main():
    rng = random.Random(0x455)
    # x, y, c are 4-limb each; N = x*y + c can be up to 2^512.
    trials = 0
    for _ in range(200000):
        x = rng.getrandbits(256)
        y = rng.getrandbits(256)
        c = rng.getrandbits(256)
        prod = x * y + c
        limbs = [(prod >> (64 * i)) & M64 for i in range(8)]
        out = fold(limbs)
        got = to_num(out)
        if got != prod % N:
            print("MISMATCH", hex(x), hex(y), hex(c), hex(got), hex(prod % N))
            return 1
        trials += 1
    # Boundary (x,y,c) triples: all-ones, zero, and the largest product.
    allones = (1 << 256) - 1
    cases = [
        (allones, allones, allones),
        (0, 0, 0),
        (allones, allones, 0),
        (1 << 255, allones, allones),
    ]
    for x, y, c in cases:
        prod = x * y + c
        limbs = [(prod >> (64 * i)) & M64 for i in range(8)]
        out = fold(limbs)
        got = to_num(out)
        if got != prod % N:
            print("BOUNDARY MISMATCH", hex(x), hex(y), hex(c), got, prod % N)
            return 1
        trials += 1
    # Also drive the fold directly on an all-ones 8-limb value (max 512-bit).
    allones8 = [(1 << 64) - 1] * 8
    got = to_num(fold(allones8))
    want = to_num(allones8) % N
    if got != want:
        print("BOUNDARY MISMATCH allones8", got, want)
        return 1
    trials += 1
    print(f"OK: {trials} cases, fold(x*y+c) == (x*y+c) MOD n_25519")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
