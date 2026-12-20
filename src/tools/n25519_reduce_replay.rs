//! Native port of `tools/n25519_reduce_replay.py` (T11.131.7a).
//!
//! Faithful word-level simulation of the `bignum_madd_n25519` reduction
//! sequence. It reads no proof file; the modulus and instruction constants are
//! taken from the public implementation source/object described by the Python
//! prototype. **Not on the verdict path.**

const M64: u64 = u64::MAX;
const N0: u64 = 0x5812631a5cf5d3ed;
const N1: u64 = 0x14def9dea2f79cd6;
const N3: u64 = 0x1000000000000000;

fn mul64(a: u64, b: u64) -> (u64, u64) {
    let p = (a as u128) * (b as u128);
    ((p & M64 as u128) as u64, (p >> 64) as u64)
}

fn reduce0(mut m3: u64, mut m2: u64, mut m1: u64, mut m0: u64) -> (u64, u64, u64, u64) {
    let mut rbx = m3 >> 60;
    m3 &= (1u64 << 60) - 1;
    let (rax, rdx) = mul64(rbx, N0);
    let rbp = rax;
    let mut rcx = rdx;
    let (rax, rdx) = mul64(rbx, N1);
    let carry = if (rcx as u128 + rax as u128) >> 64 != 0 {
        1
    } else {
        0
    };
    let (rax, rdx) = mul64(rbx, N1);
    rcx = rcx.wrapping_add(rax);
    // Mirror Python: rdx += 1 if the wrapped rcx < rax.
    let mut rdx = rdx.wrapping_add(if rcx < rax { 1 } else { 0 });

    let mut acc = m0 as i128 - rbp as i128;
    let mut borrow = if acc < 0 { 1i128 } else { 0 };
    m0 = (acc & M64 as i128) as u64;
    acc = m1 as i128 - rcx as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m1 = (acc & M64 as i128) as u64;
    acc = m2 as i128 - rdx as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m2 = (acc & M64 as i128) as u64;
    acc = m3 as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m3 = (acc & M64 as i128) as u64;
    let mask = if borrow != 0 { M64 } else { 0 };
    let rax = N0 & mask;
    rdx = N1 & mask;
    rbx = 0x1000000000000000 & rax;
    let mut carry: u128 = m0 as u128 + rax as u128;
    m0 = (carry & M64 as u128) as u64;
    carry = m1 as u128 + rdx as u128 + (carry >> 64);
    m1 = (carry & M64 as u128) as u64;
    carry = m2 as u128 + (carry >> 64);
    m2 = (carry & M64 as u128) as u64;
    m3 = m3.wrapping_add(rbx).wrapping_add((carry >> 64) as u64);
    (m3, m2, m1, m0)
}

fn reduce(mut m4: u64, mut m3: u64, mut m2: u64, mut m1: u64, mut m0: u64) -> (u64, u64, u64, u64) {
    let mut rbx = ((m4 << 4) | (m3 >> 60)) & M64;
    m4 >>= 60;
    rbx = rbx.wrapping_sub(m4);
    m3 = ((m3 << 4) & M64) >> 4;
    m3 = (m3 | (m4 << 60)) & M64;
    let (rax, rdx) = mul64(rbx, N0);
    let rbp = rax;
    let mut rcx = rdx;
    let (rax, rdx) = mul64(rbx, N1);
    rcx = rcx.wrapping_add(rax);
    let mut rdx = rdx.wrapping_add(if rcx < rax { 1 } else { 0 });

    let mut acc = m0 as i128 - rbp as i128;
    let mut borrow = if acc < 0 { 1i128 } else { 0 };
    m0 = (acc & M64 as i128) as u64;
    acc = m1 as i128 - rcx as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m1 = (acc & M64 as i128) as u64;
    acc = m2 as i128 - rdx as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m2 = (acc & M64 as i128) as u64;
    acc = m3 as i128 - borrow;
    borrow = if acc < 0 { 1 } else { 0 };
    m3 = (acc & M64 as i128) as u64;
    let mask = if borrow != 0 { M64 } else { 0 };
    let rax = N0 & mask;
    rdx = N1 & mask;
    let rbx = 0x1000000000000000 & rax;
    let mut carry: u128 = m0 as u128 + rax as u128;
    m0 = (carry & M64 as u128) as u64;
    carry = m1 as u128 + rdx as u128 + (carry >> 64);
    m1 = (carry & M64 as u128) as u64;
    carry = m2 as u128 + (carry >> 64);
    m2 = (carry & M64 as u128) as u64;
    m3 = (m3 as u128 + rbx as u128 + (carry >> 64)) as u64;
    (m3, m2, m1, m0)
}

/// Apply the object's reduction sequence to an 8-limb little-endian value.
fn fold(value8: [u64; 8]) -> [u64; 4] {
    let [r8, r9, r10, r11, r12, r13, r14, r15] = value8;
    let (r15, r14, r13, r12) = reduce0(r15, r14, r13, r12);
    let (r14, r13, r12, r11) = reduce(r15, r14, r13, r12, r11);
    let (r13, r12, r11, r10) = reduce(r14, r13, r12, r11, r10);
    let (r12, r11, r10, r9) = reduce(r13, r12, r11, r10, r9);
    let (r11, r10, r9, r8) = reduce(r12, r11, r10, r9, r8);
    [r8, r9, r10, r11]
}

fn to_limbs4(limbs: [u64; 4]) -> [u64; 4] {
    limbs
}

fn mul_add_256(x: [u64; 4], y: [u64; 4], c: [u64; 4]) -> [u64; 8] {
    let mut out = [0u64; 8];
    for i in 0..4 {
        let mut carry: u128 = 0;
        for j in 0..4 {
            let prod = (x[i] as u128) * (y[j] as u128) + out[i + j] as u128 + carry;
            out[i + j] = (prod & M64 as u128) as u64;
            carry = prod >> 64;
        }
        let mut k = i + 4;
        while carry != 0 && k < 8 {
            let sum = out[k] as u128 + carry;
            out[k] = (sum & M64 as u128) as u64;
            carry = sum >> 64;
            k += 1;
        }
    }
    let mut carry: u128 = 0;
    for i in 0..4 {
        let sum = out[i] as u128 + c[i] as u128 + carry;
        out[i] = (sum & M64 as u128) as u64;
        carry = sum >> 64;
    }
    let mut k = 4;
    while carry != 0 && k < 8 {
        let sum = out[k] as u128 + carry;
        out[k] = (sum & M64 as u128) as u64;
        carry = sum >> 64;
        k += 1;
    }
    out
}

fn ge_n(rem: [u64; 4]) -> bool {
    let n = [N0, N1, 0u64, N3];
    for i in (0..4).rev() {
        if rem[i] != n[i] {
            return rem[i] > n[i];
        }
    }
    true
}

fn sub_n(rem: &mut [u64; 4]) {
    let n = [N0, N1, 0u64, N3];
    let mut borrow: i128 = 0;
    for i in 0..4 {
        let diff = rem[i] as i128 - n[i] as i128 - borrow;
        borrow = if diff < 0 { 1 } else { 0 };
        rem[i] = (diff & M64 as i128) as u64;
    }
}

fn mod_n(value: [u64; 8]) -> [u64; 4] {
    let mut rem = [0u64; 4];
    for bit in (0..512).rev() {
        let limb = bit / 64;
        let shift = bit % 64;
        let b = (value[limb] >> shift) & 1;
        let mut carry = b;
        for limb in rem.iter_mut() {
            let next = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = next;
        }
        if ge_n(rem) {
            sub_n(&mut rem);
        }
    }
    rem
}

fn limbs_to_u64s(prng: &mut SplitMix) -> [u64; 4] {
    [
        prng.next_u64(),
        prng.next_u64(),
        prng.next_u64(),
        prng.next_u64(),
    ]
}

struct SplitMix {
    state: u64,
}

impl SplitMix {
    fn new(seed: u64) -> Self {
        SplitMix { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

fn check_case(x: [u64; 4], y: [u64; 4], c: [u64; 4]) -> bool {
    let prod = mul_add_256(x, y, c);
    let got = to_limbs4(fold(prod));
    got == mod_n(prod)
}

pub fn run_cli(_argv: &[String]) -> i32 {
    let mut prng = SplitMix::new(0x455);
    let mut trials = 0u64;
    for _ in 0..200_000 {
        let x = limbs_to_u64s(&mut prng);
        let y = limbs_to_u64s(&mut prng);
        let c = limbs_to_u64s(&mut prng);
        if !check_case(x, y, c) {
            println!("MISMATCH {:016x?} {:016x?} {:016x?}", x, y, c);
            return 1;
        }
        trials += 1;
    }
    let allones = [M64; 4];
    for (x, y, c) in [
        (allones, allones, allones),
        ([0; 4], [0; 4], [0; 4]),
        (allones, allones, [0; 4]),
        ([0, 0, 0, 1u64 << 63], allones, allones),
    ] {
        if !check_case(x, y, c) {
            println!("BOUNDARY MISMATCH");
            return 1;
        }
        trials += 1;
    }
    let allones8 = [M64; 8];
    let got = fold(allones8);
    let want = mod_n(allones8);
    if got != want {
        println!("BOUNDARY MISMATCH allones8");
        return 1;
    }
    trials += 1;
    println!("OK: {trials} cases, fold(x*y+c) == (x*y+c) MOD n_25519");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_all_ones_boundaries_match_mod_n() {
        assert!(check_case([0; 4], [0; 4], [0; 4]));
        assert!(check_case([M64; 4], [M64; 4], [M64; 4]));
        let allones8 = [M64; 8];
        assert_eq!(fold(allones8), mod_n(allones8));
    }
}
