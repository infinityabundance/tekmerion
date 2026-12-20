//! Native port of `tools/dev_corpus_mont.py` (T11.131.6).
//! Currently provides the constants and instruction builders shared with the
//! Montgomery corpus generators. **Not on the verdict path.**

use crate::tools::corpus_util::{mod_inverse_u64, BigUint};

pub type Ins = (String, String, String);

pub const WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const MONTMUL_WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];

pub fn modulus_constants(n: usize) -> Result<BTreeMapLike, String> {
    let c = 0x1_0000_0000u64 + (2 * n as u64 + 1);
    if c % 2 != 1 {
        return Err("internal: C must be odd".to_string());
    }
    let modulus = {
        let mut value = BigUint::from_pow2(64 * n as u32);
        value
            .sub_assign(&BigUint::from_u64(c))
            .map_err(|e| format!("internal: {e}"))?;
        value.to_decimal()
    };
    let m = mod_inverse_u64(c).map_err(|e| format!("internal: {e}"))?;
    if c.wrapping_mul(m) != 1 {
        return Err("internal: m*C != 1 mod 2^64".to_string());
    }
    let r = BigUint::from_pow2(64 * n as u32).to_decimal();
    Ok(BTreeMapLike {
        n,
        name: format!("p_dev_n{n}"),
        modulus,
        c,
        small_c: 2 * n as u64 + 1,
        m,
        r,
    })
}

#[derive(Debug, Clone)]
pub struct BTreeMapLike {
    pub n: usize,
    pub name: String,
    pub modulus: String,
    pub c: u64,
    pub small_c: u64,
    pub m: u64,
    pub r: String,
}

pub fn build_montmul_instructions(n: usize, m: u64, c: u64) -> Vec<Ins> {
    let t = |i: usize| format!("x{}", 12 + i);
    let mut ins: Vec<Ins> = Vec::new();
    let mut emit = |mnemonic: &str, operands: &str, note: &str| {
        ins.push((mnemonic.to_string(), operands.to_string(), note.to_string()));
    };
    let chunks: Vec<u64> = (0..4).map(|k| (m >> (16 * k)) & 0xFFFF).collect();
    emit(
        "movz",
        &format!("x4, #0x{:x}", chunks[0]),
        "m = C^-1 mod 2^64",
    );
    for k in 1..4 {
        emit(
            "movk",
            &format!("x4, #0x{:x}, lsl #{}", chunks[k], 16 * k),
            "",
        );
    }
    let small_c = c - (1u64 << 32);
    emit("mov", &format!("x3, #0x{small_c:x}"), "C = 2^(64n) - p");
    emit("orr", "x3, x3, #0x100000000", "");
    for i in 0..2 * n {
        emit("mov", &format!("{}, xzr", t(i)), "T = 0");
    }
    for i in 0..n {
        emit(
            "ldr",
            &format!("x6, [x2, #0x{:x}]", 8 * i),
            &format!("b_{i}"),
        );
        emit("mov", "x9, xzr", "carry = 0");
        for j in 0..n {
            let k = i + j;
            emit(
                "ldr",
                &format!("x5, [x1, #0x{:x}]", 8 * j),
                &format!("a_{j}"),
            );
            emit("mul", "x8, x5, x6", &format!("lo of a_{j}*b_{i}"));
            emit("umulh", "x7, x5, x6", &format!("hi of a_{j}*b_{i}"));
            emit("adds", "x8, x8, x9", "lo += carry");
            emit("adcs", "x7, x7, xzr", "hi += CF");
            emit(
                "adds",
                &format!("x8, x8, {}", t(k)),
                &format!("lo += T_{k}"),
            );
            emit("adcs", "x7, x7, xzr", "hi += CF");
            emit("mov", &format!("{}, x8", t(k)), &format!("T_{k} = lo"));
            emit("mov", "x9, x7", "carry = hi");
        }
        emit("mov", &format!("{}, x9", t(i + n)), "top carry");
    }
    emit("mov", "x10, xzr", "net top = 0");
    for i in 0..n {
        emit(
            "mul",
            &format!("x11, {}, x4", t(i)),
            &format!("q_{i} = T_{i}*m"),
        );
        emit("mul", "x8, x11, x3", "lo(q_i*C)");
        emit("umulh", "x7, x11, x3", "hi(q_i*C)");
        emit(
            "subs",
            &format!("{}, {}, x8", t(i), t(i)),
            &format!("T_{i} -= lo (zeroes)"),
        );
        emit(
            "sbcs",
            &format!("{}, {}, x7", t(i + 1), t(i + 1)),
            "propagate hi",
        );
        for k in (i + 2)..(2 * n) {
            emit(
                "sbcs",
                &format!("{}, {}, xzr", t(k), t(k)),
                "propagate borrow",
            );
        }
        emit("adc", "x5, xzr, xzr", "CF (1 = no borrow)");
        emit(
            "adds",
            &format!("{}, {}, x11", t(n + i), t(n + i)),
            "T_{n+i} += q_i",
        );
        for k in (n + i + 1)..(2 * n) {
            emit(
                "adcs",
                &format!("{}, {}, xzr", t(k), t(k)),
                "propagate carry",
            );
        }
        emit("adc", "x10, x10, xzr", "top += add carry");
        emit("add", "x10, x10, x5", "top += CF");
        emit("sub", "x10, x10, #0x1", "top -= 1");
    }
    emit("adds", &format!("{}, {}, x3", t(0), t(n)), "S = R + C");
    for k in 1..n {
        emit("adcs", &format!("{}, {}, xzr", t(k), t(n + k)), "S limb");
    }
    emit("adc", "x9, xzr, xzr", "carry out of R+C");
    emit("orr", "x10, x10, x9", "cond = top | carry");
    emit("sub", "x5, xzr, x10", "mask = -cond");
    for k in 0..n {
        emit("and", &format!("x6, {}, x5", t(k)), "S & mask");
        emit("bic", &format!("x7, {}, x5", t(n + k)), "R & ~mask");
        emit("orr", &format!("{}, x6, x7", t(n + k)), "select R or R-p");
    }
    let mut i = 0usize;
    while i + 1 < n {
        let off = 8 * i;
        let mem = if off == 0 {
            "[x0]".to_string()
        } else {
            format!("[x0, #0x{off:x}]")
        };
        emit(
            "stp",
            &format!("{}, {}, {}", t(n + i), t(n + i + 1), mem),
            "result limbs",
        );
        i += 2;
    }
    if i < n {
        emit(
            "str",
            &format!("{}, [x0, #0x{:x}]", t(n + i), 8 * i),
            "result limb (odd width)",
        );
    }
    emit("ret", "", "");
    ins
}
