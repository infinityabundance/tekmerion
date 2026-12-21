//! Native port of `tools/dev_corpus_tomont_real.py` (T11.131.6d).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::exact_int::ExactInt;
use crate::tools::dev_corpus_common::{
    big_decimal, big_from_u64, big_hex, big_is_odd, big_limbs_u64, big_mod, big_mod_mul, big_pow2,
    emit, histogram, histogram_ins, json_histogram, parse_x86_disassembly, x86_layout, ArmMachine,
    Ins, Rng,
};
use crate::tools::py_json::J;
use crate::tools::sha256;

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn c384() -> ExactInt {
    big_pow2(128)
        .add(&big_pow2(96))
        .sub(&big_pow2(32))
        .add(&big_from_u64(1))
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub class: String,
    pub arch: String,
    pub n: usize,
    pub name: String,
    pub modulus: ExactInt,
    pub r: ExactInt,
    pub residue: ExactInt,
    pub family: String,
    pub c: Option<ExactInt>,
    pub c_limbs: Option<Vec<u64>>,
    pub p_limbs: Vec<u64>,
    pub symbol: String,
    pub theorem: String,
    pub exec_name: String,
}

pub fn modulus_specs() -> Vec<Spec> {
    let c = c384();
    let p384 = big_pow2(384).sub(&c);
    let p521 = big_pow2(521).sub(&big_from_u64(1));
    let r384 = big_pow2(384);
    let r576 = big_pow2(576);
    vec![
        Spec {
            class: "p384_like_multi_limb".to_string(),
            arch: "arm".to_string(),
            n: 6,
            name: "p_384".to_string(),
            residue: big_mod(&r384, &p384),
            modulus: p384.clone(),
            r: r384.clone(),
            family: "tomont_real_p384_like".to_string(),
            c: Some(c.clone()),
            c_limbs: Some(big_limbs_u64(&c, 3)),
            p_limbs: big_limbs_u64(&p384, 6),
            symbol: "bignum_tomont_real_p384".to_string(),
            theorem: "P_TOMONT_REAL_P384_CORRECT".to_string(),
            exec_name: "P_TOMONT_REAL_P384_EXEC".to_string(),
        },
        Spec {
            class: "p521_like_shift".to_string(),
            arch: "arm".to_string(),
            n: 9,
            name: "p_521".to_string(),
            residue: big_mod(&r576, &p521),
            modulus: p521.clone(),
            r: r576,
            family: "tomont_real_p521_like".to_string(),
            c: None,
            c_limbs: None,
            p_limbs: big_limbs_u64(&p521, 9),
            symbol: "bignum_tomont_real_p521".to_string(),
            theorem: "P_TOMONT_REAL_P521_CORRECT".to_string(),
            exec_name: "P_TOMONT_REAL_P521_EXEC".to_string(),
        },
        Spec {
            class: "p384_like_multi_limb".to_string(),
            arch: "x86".to_string(),
            n: 6,
            name: "p_384".to_string(),
            residue: big_mod(&r384, &p384),
            modulus: p384.clone(),
            r: r384,
            family: "tomont_real_p384_like".to_string(),
            c: Some(c.clone()),
            c_limbs: Some(big_limbs_u64(&c, 3)),
            p_limbs: big_limbs_u64(&p384, 6),
            symbol: "bignum_tomont_real_x86_p384".to_string(),
            theorem: "P_TOMONT_REAL_X86_P384_CORRECT".to_string(),
            exec_name: "P_TOMONT_REAL_X86_P384_EXEC".to_string(),
        },
    ]
}

fn mem(base: &str, off: usize) -> String {
    if off == 0 {
        format!("[{base}]")
    } else {
        format!("[{base}, #0x{off:x}]")
    }
}

fn load_constant(ins: &mut Vec<Ins>, reg: &str, value: u64) {
    use crate::tools::dev_corpus_common::emit;
    for k in 0..4 {
        let chunk = (value >> (16 * k)) & 0xFFFF;
        if k == 0 {
            emit(
                ins,
                "movz",
                &format!("{reg}, #0x{chunk:04x}, lsl #0"),
                &format!("{reg} constant bits 0..15"),
            );
        } else {
            emit(
                ins,
                "movk",
                &format!("{reg}, #0x{chunk:04x}, lsl #{}", 16 * k),
                &format!("{reg} constant bits {}..{}", 16 * k, 16 * k + 15),
            );
        }
    }
}

fn add_term_p384(
    ins: &mut Vec<Ins>,
    out: &str,
    cw: &[String],
    prev_cw: &Option<String>,
    k: usize,
    reg: &str,
    desc: &str,
    acc_set: &mut bool,
    cur_cw: &mut Option<String>,
    cw_init: &mut bool,
    prefix: &str,
) {
    if !*acc_set {
        emit(
            ins,
            "mov",
            &format!("{out}, {reg}"),
            &format!("{prefix} col{k} start {desc}"),
        );
        *acc_set = true;
        return;
    }
    if cur_cw.is_none() {
        let mut candidate = cw[k % 2].clone();
        if Some(candidate.clone()) == *prev_cw {
            candidate = cw[(k + 1) % 2].clone();
        }
        *cur_cw = Some(candidate);
    }
    let carry_reg = cur_cw.clone().unwrap();
    if !*cw_init {
        emit(
            ins,
            "mov",
            &format!("{carry_reg}, xzr"),
            &format!("{prefix} col{k} carry init"),
        );
        *cw_init = true;
    }
    emit(
        ins,
        "adds",
        &format!("{out}, {out}, {reg}"),
        &format!("{prefix} col{k} add {desc}"),
    );
    emit(
        ins,
        "adc",
        &format!("{carry_reg}, {carry_reg}, xzr"),
        &format!("{prefix} col{k} carry"),
    );
}

fn emit_product_p384(
    ins: &mut Vec<Ins>,
    c_limbs: &[u64],
    digit_regs: &[String],
    nd: usize,
    out_regs: &[String],
    prefix: &str,
) -> Option<String> {
    let ph: Vec<String> = (0..3).map(|j| format!("x{}", 20 + j)).collect();
    let lo = "x23";
    let cw = vec!["x24".to_string(), "x25".to_string()];
    let nonunit: Vec<usize> = (0..3)
        .filter(|j| c_limbs[*j] != 0 && c_limbs[*j] != 1)
        .collect();
    let mut prev_cw: Option<String> = None;
    for k in 0..out_regs.len() {
        let mut old_terms: Vec<(String, String)> = Vec::new();
        if let Some(pc) = &prev_cw {
            old_terms.push((pc.clone(), format!("{prefix} carry from col{}", k - 1)));
        }
        for j in &nonunit {
            let i_prev = (k as isize - 1) - (*j as isize);
            if i_prev >= 0 && (i_prev as usize) < nd {
                old_terms.push((ph[*j].clone(), format!("{prefix} high col{} j{j}", k - 1)));
            }
        }
        let mut direct: Vec<(String, String)> = Vec::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for j in 0..3usize {
            if k >= j {
                let i = k - j;
                if i < nd && c_limbs[j] != 0 {
                    if c_limbs[j] == 1 {
                        direct.push((digit_regs[i].clone(), format!("{prefix} direct a{i}")));
                    } else {
                        pairs.push((i, j));
                    }
                }
            }
        }
        let mut acc_set = false;
        let mut cur_cw: Option<String> = None;
        let mut cw_init = false;
        for (reg, desc) in &old_terms {
            add_term_p384(
                ins,
                &out_regs[k],
                &cw,
                &prev_cw,
                k,
                reg,
                desc,
                &mut acc_set,
                &mut cur_cw,
                &mut cw_init,
                prefix,
            );
        }
        for (reg, desc) in &direct {
            add_term_p384(
                ins,
                &out_regs[k],
                &cw,
                &prev_cw,
                k,
                reg,
                desc,
                &mut acc_set,
                &mut cur_cw,
                &mut cw_init,
                prefix,
            );
        }
        for (i, j) in pairs {
            emit(
                ins,
                "mul",
                &format!("{lo}, {}, x{}", digit_regs[i], 8 + j),
                &format!("{prefix} lo a{i}*c{j}"),
            );
            emit(
                ins,
                "umulh",
                &format!("{}, {}, x{}", ph[j], digit_regs[i], 8 + j),
                &format!("{prefix} hi a{i}*c{j}"),
            );
            add_term_p384(
                ins,
                &out_regs[k],
                &cw,
                &prev_cw,
                k,
                lo,
                &format!("{prefix} lo({i},{j})"),
                &mut acc_set,
                &mut cur_cw,
                &mut cw_init,
                prefix,
            );
        }
        if !acc_set {
            emit(
                ins,
                "mov",
                &format!("{}, xzr", out_regs[k]),
                &format!("{prefix} col{k} zero"),
            );
            prev_cw = None;
        } else {
            prev_cw = cur_cw;
        }
    }
    prev_cw
}

pub fn arm_p384_instructions(spec: &Spec) -> Result<Vec<Ins>, String> {
    let c_limbs = spec
        .c_limbs
        .clone()
        .ok_or_else(|| "ARM p384 generator requires C limbs".to_string())?;
    let p_limbs = &spec.p_limbs;
    let d: Vec<String> = (0..6).map(|i| format!("x{}", 2 + i)).collect();
    let cregs: Vec<String> = (0..3).map(|j| format!("x{}", 8 + j)).collect();
    let t: Vec<String> = (0..9).map(|i| format!("x{}", 11 + i)).collect();
    let mut ins = Vec::new();
    for i in 0..6 {
        emit(
            &mut ins,
            "ldr",
            &format!("{}, {}", d[i], mem("x1", 8 * i)),
            &format!("input limb {i}"),
        );
    }
    for (j, val) in c_limbs.iter().enumerate() {
        load_constant(&mut ins, &cregs[j], *val);
    }
    let final_cw = emit_product_p384(&mut ins, &c_limbs, &d, 6, &t[..8], "T");
    match final_cw {
        None => emit(
            &mut ins,
            "mov",
            &format!("{}, xzr", t[8]),
            "T top carry absent",
        ),
        Some(cw) => emit(
            &mut ins,
            "mov",
            &format!("{}, {cw}", t[8]),
            "T limb 8 = carry word of column 7",
        ),
    }
    let h = &t[6..9];
    let p: Vec<String> = (0..5).map(|i| format!("x{}", 2 + i)).collect();
    let _p_carry = emit_product_p384(&mut ins, &c_limbs, h, 3, &p, "P");
    let x: Vec<String> = (0..6).map(|i| format!("x{}", 2 + i)).collect();
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, {}", x[0], t[0], p[0]),
        "X limb 0 = T_low0 + P0",
    );
    for i in 1..5 {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, {}", x[i], t[i], p[i]),
            &format!("X limb {i} = T_low{i}+P{i}+carry"),
        );
    }
    emit(
        &mut ins,
        "adcs",
        &format!("{}, {}, xzr", x[5], t[5]),
        "X limb 5 = T_low5 + carry",
    );
    let one = "x29";
    emit(
        &mut ins,
        "movz",
        &format!("{one}, #0x0001, lsl #0"),
        "constant one for flag save",
    );
    emit(
        &mut ins,
        "csel",
        "x26, x29, xzr, hs",
        "save carry-out of X = 1 if overflow",
    );
    let pregs: Vec<String> = (0..6).map(|i| format!("x{}", 20 + i)).collect();
    for (i, val) in p_limbs.iter().enumerate() {
        load_constant(&mut ins, &pregs[i], *val);
    }
    let dd: Vec<String> = (0..6).map(|i| format!("x{}", 11 + i)).collect();
    emit(
        &mut ins,
        "subs",
        &format!("{}, {}, {}", dd[0], x[0], pregs[0]),
        "D0 = X0 - p0",
    );
    for i in 1..6 {
        emit(
            &mut ins,
            "sbcs",
            &format!("{}, {}, {}", dd[i], x[i], pregs[i]),
            &format!("D{i} = X{i} - p{i} - borrow"),
        );
    }
    for i in 0..6 {
        emit(
            &mut ins,
            "csel",
            &format!("{}, {}, {}, hs", dd[i], dd[i], x[i]),
            &format!("Xsel{i} = no-borrow ? D{i} : X{i}"),
        );
    }
    let z = &pregs;
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, {}", z[0], x[0], cregs[0]),
        "Z0 = X0 + c0",
    );
    emit(
        &mut ins,
        "adcs",
        &format!("{}, {}, {}", z[1], x[1], cregs[1]),
        "Z1 = X1 + c1 + carry",
    );
    emit(
        &mut ins,
        "adcs",
        &format!("{}, {}, {}", z[2], x[2], cregs[2]),
        "Z2 = X2 + c2 + carry",
    );
    for i in 3..6 {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, xzr", z[i], x[i]),
            &format!("Z{i} = X{i} + carry"),
        );
    }
    emit(&mut ins, "cmp", "x26, #0x0", "test saved overflow flag");
    let w = &x;
    for i in 0..6 {
        emit(
            &mut ins,
            "csel",
            &format!("{}, {}, {}, ne", w[i], z[i], dd[i]),
            &format!("W{i} = overflow ? Z{i} : Xsel{i}"),
        );
    }
    for i in 0..6 {
        emit(
            &mut ins,
            "str",
            &format!("{}, {}", w[i], mem("x0", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

fn add_term_p521(
    ins: &mut Vec<Ins>,
    out: &str,
    cw: &[String],
    prev_cw: &Option<String>,
    k: usize,
    reg: &str,
    desc: &str,
    acc_set: &mut bool,
    cur_cw: &mut Option<String>,
    cw_init: &mut bool,
) {
    if !*acc_set {
        emit(
            ins,
            "mov",
            &format!("{out}, {reg}"),
            &format!("{desc} start"),
        );
        *acc_set = true;
        return;
    }
    if cur_cw.is_none() {
        let mut candidate = cw[k % 2].clone();
        if Some(candidate.clone()) == *prev_cw {
            candidate = cw[(k + 1) % 2].clone();
        }
        *cur_cw = Some(candidate);
    }
    let carry_reg = cur_cw.clone().unwrap();
    if !*cw_init {
        emit(
            ins,
            "mov",
            &format!("{carry_reg}, xzr"),
            &format!("P col{k} carry init"),
        );
        *cw_init = true;
    }
    emit(
        ins,
        "adds",
        &format!("{out}, {out}, {reg}"),
        &format!("P col{k} add {desc}"),
    );
    emit(
        ins,
        "adc",
        &format!("{carry_reg}, {carry_reg}, xzr"),
        &format!("P col{k} carry"),
    );
}

pub fn arm_p521_instructions(spec: &Spec) -> Result<Vec<Ins>, String> {
    let mut ins = Vec::new();
    let n = 9usize;
    let d: Vec<String> = (0..n).map(|i| format!("x{}", 2 + i)).collect();
    let p_limbs = &spec.p_limbs;
    let c55: u64 = 1 << 55;
    let c512: u64 = 512;
    for i in 0..n {
        emit(
            &mut ins,
            "ldr",
            &format!("{}, {}", d[i], mem("x1", 8 * i)),
            &format!("input limb {i}"),
        );
    }
    load_constant(&mut ins, "x11", c55);
    load_constant(&mut ins, "x12", c512);
    let t: Vec<String> = (0..10).map(|i| format!("x{}", 18 + i)).collect();
    let lo = "x13";
    let ph = "x14";
    let cw = vec!["x15".to_string(), "x16".to_string()];
    let mut prev_cw: Option<String> = None;
    for k in 0..10usize {
        let out = &t[k];
        let mut cur_cw: Option<String> = None;
        let mut cw_init = false;
        let mut acc_set = false;
        if k > 0 {
            if let Some(pc) = &prev_cw {
                add_term_p521(
                    &mut ins,
                    out,
                    &cw,
                    &prev_cw,
                    k,
                    pc,
                    &format!("P col{k} carry from col{}", k - 1),
                    &mut acc_set,
                    &mut cur_cw,
                    &mut cw_init,
                );
            }
            add_term_p521(
                &mut ins,
                out,
                &cw,
                &prev_cw,
                k,
                ph,
                &format!("P col{k} high col{}", k - 1),
                &mut acc_set,
                &mut cur_cw,
                &mut cw_init,
            );
        }
        if k < n {
            emit(
                &mut ins,
                "mul",
                &format!("{lo}, x{}, x11", 2 + k),
                &format!("P col{k} lo a{k}*c55"),
            );
            emit(
                &mut ins,
                "umulh",
                &format!("{ph}, x{}, x11", 2 + k),
                &format!("P col{k} hi a{k}*c55"),
            );
            add_term_p521(
                &mut ins,
                out,
                &cw,
                &prev_cw,
                k,
                lo,
                &format!("P col{k} lo({k})"),
                &mut acc_set,
                &mut cur_cw,
                &mut cw_init,
            );
        }
        prev_cw = cur_cw;
    }
    emit(&mut ins, "mul", "x13, x26, x11", "lo T8*c55");
    emit(&mut ins, "umulh", "x14, x26, x11", "hi_part = T8 >> 9");
    emit(&mut ins, "mul", "x15, x14, x12", "512*hi_part");
    emit(
        &mut ins,
        "umulh",
        "x16, x14, x12",
        "high 512*hi_part (zero)",
    );
    emit(&mut ins, "subs", "x26, x26, x15", "L8 = T8 - 512*hi_part");
    emit(&mut ins, "mul", "x15, x27, x11", "lo T9*2^55");
    emit(&mut ins, "umulh", "x16, x27, x11", "hi T9*2^55");
    emit(
        &mut ins,
        "adds",
        "x15, x15, x14",
        "H0 = lo T9*2^55 + hi_part",
    );
    emit(&mut ins, "adc", "x16, x16, xzr", "H1 = hi T9*2^55 + carry");
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, x15", t[0], t[0]),
        "S0 = L0 + H0",
    );
    emit(
        &mut ins,
        "adcs",
        &format!("{}, {}, x16", t[1], t[1]),
        "S1 = L1 + H1 + carry",
    );
    for i in 2..9 {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, xzr", t[i], t[i]),
            &format!("S{i} = L{i} + carry"),
        );
    }
    for i in 0..9 {
        load_constant(&mut ins, &format!("x{}", 2 + i), p_limbs[i]);
        if i == 0 {
            emit(
                &mut ins,
                "subs",
                &format!("x{}, {}, x{}", 2 + i, t[i], 2 + i),
                "D0 = S0 - p0",
            );
        } else {
            emit(
                &mut ins,
                "sbcs",
                &format!("x{}, {}, x{}", 2 + i, t[i], 2 + i),
                &format!("D{i} = S{i} - p{i} - borrow"),
            );
        }
    }
    for i in 0..9 {
        emit(
            &mut ins,
            "csel",
            &format!("{}, x{}, {}, hs", t[i], 2 + i, t[i]),
            &format!("result{i} = no-borrow ? D{i} : S{i}"),
        );
    }
    for i in 0..9 {
        emit(
            &mut ins,
            "str",
            &format!("{}, {}", t[i], mem("x0", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

fn x86_mov_imm(ins: &mut Vec<Ins>, reg: &str, value: u64, note: &str) {
    emit(ins, "mov", &format!("{reg}, 0x{value:x}"), note);
}

pub fn x86_p384_instructions(spec: &Spec) -> Result<(Vec<Ins>, Vec<String>), String> {
    if spec.n != 6 || spec.c_limbs.is_none() {
        return Err("x86 p384 generator requires n=6 with three C limbs".to_string());
    }
    let c_limbs = spec.c_limbs.as_ref().unwrap();
    let p_limbs = &spec.p_limbs;
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    let callee_saved = ["rbx", "rbp", "r12", "r13", "r14", "r15"];
    for r in callee_saved {
        emit(&mut ins, "push", r, "save callee-saved");
    }
    let mut a: Vec<String> = vec![
        "r12".to_string(),
        "r13".to_string(),
        "r14".to_string(),
        "r15".to_string(),
        "rcx".to_string(),
    ];
    for i in 0..5 {
        emit(
            &mut ins,
            "mov",
            &format!("{}, [rsi+{}]", a[i], 8 * i),
            &format!("load input limb {i}"),
        );
    }
    emit(&mut ins, "mov", "rsi, [rsi+40]", "load input limb 5");
    a.push("rsi".to_string());
    x86_mov_imm(&mut ins, "rbx", c_limbs[0], "C limb 0 constant");
    x86_mov_imm(&mut ins, "rbp", c_limbs[1], "C limb 1 constant");
    emit(&mut ins, "mov", "r8, 0", "clear pending high c0");
    emit(&mut ins, "mov", "r9, 0", "clear pending high c1");
    for k in 0..8usize {
        let out = if k <= 5 {
            "r10".to_string()
        } else if k == 6 {
            a[0].clone()
        } else {
            a[1].clone()
        };
        if k == 0 {
            emit(&mut ins, "mov", &format!("{out}, 0"), "column 0 start");
        } else {
            emit(
                &mut ins,
                "mov",
                &format!("{out}, r11"),
                &format!("column {k} carry-in"),
            );
        }
        emit(
            &mut ins,
            "mov",
            "r11, 0",
            &format!("column {k} carry accumulator reset"),
        );
        let add_term = |ins: &mut Vec<Ins>, reg: &str, desc: &str| {
            emit(ins, "add", &format!("{out}, {reg}"), desc);
            emit(
                ins,
                "adc",
                "r11, 0",
                &format!("column {k} carry accumulate"),
            );
        };
        for (j, ph) in [(0usize, "r8"), (1usize, "r9")] {
            let i_prev = (k as isize - 1) - (j as isize);
            if i_prev >= 0 && i_prev <= 5 {
                add_term(&mut ins, ph, &format!("high j{j} from column {}", k - 1));
            }
        }
        if k >= 2 {
            let i = k - 2;
            if i <= 5 {
                add_term(&mut ins, &a[i], &format!("direct a{i}*C2"));
            }
        }
        for (j, (creg, ph)) in [(0usize, ("rbx", "r8")), (1usize, ("rbp", "r9"))] {
            if k >= j {
                let i = k - j;
                if i <= 5 {
                    emit(
                        &mut ins,
                        "mov",
                        &format!("rax, {}", a[i]),
                        &format!("load a{i}"),
                    );
                    emit(&mut ins, "mul", creg, &format!("a{i} * C{j}"));
                    emit(
                        &mut ins,
                        "mov",
                        &format!("{ph}, rdx"),
                        &format!("save high a{i}*C{j}"),
                    );
                    add_term(&mut ins, "rax", &format!("lo a{i}*C{j}"));
                }
            }
        }
        if k <= 5 {
            emit(
                &mut ins,
                "mov",
                &format!("[rdi+{}], {out}", 8 * k),
                &format!("store T{k} to output scratch"),
            );
        }
        if k == 7 {
            emit(
                &mut ins,
                "mov",
                &format!("{}, r11", a[2]),
                "H2 = T8 carry from column 7",
            );
        }
    }
    emit(&mut ins, "mov", "r8, 0", "clear pending high c0 for P");
    emit(&mut ins, "mov", "r9, 0", "clear pending high c1 for P");
    emit(&mut ins, "mov", "rcx, 0", "X carry initialise");
    let h = [a[0].clone(), a[1].clone(), a[2].clone()];
    for k in 0..5usize {
        if k == 0 {
            emit(&mut ins, "mov", "r10, 0", "P column 0 start");
        } else {
            emit(
                &mut ins,
                "mov",
                "r10, r11",
                &format!("P column {k} carry-in"),
            );
        }
        emit(
            &mut ins,
            "mov",
            "r11, 0",
            &format!("P column {k} carry accumulator reset"),
        );
        let add_p = |ins: &mut Vec<Ins>, reg: &str, desc: &str| {
            emit(ins, "add", &format!("r10, {reg}"), desc);
            emit(
                ins,
                "adc",
                "r11, 0",
                &format!("P column {k} carry accumulate"),
            );
        };
        for (j, ph) in [(0usize, "r8"), (1usize, "r9")] {
            let i_prev = (k as isize - 1) - (j as isize);
            if i_prev >= 0 && i_prev <= 2 {
                add_p(&mut ins, ph, &format!("P high j{j} from column {}", k - 1));
            }
        }
        if k >= 2 {
            let i = k - 2;
            if i <= 2 {
                add_p(&mut ins, &h[i], &format!("P direct H{i}*C2"));
            }
        }
        for (j, (creg, ph)) in [(0usize, ("rbx", "r8")), (1usize, ("rbp", "r9"))] {
            if k >= j {
                let i = k - j;
                if i <= 2 {
                    emit(
                        &mut ins,
                        "mov",
                        &format!("rax, {}", h[i]),
                        &format!("load H{i}"),
                    );
                    emit(&mut ins, "mul", creg, &format!("H{i} * C{j}"));
                    emit(
                        &mut ins,
                        "mov",
                        &format!("{ph}, rdx"),
                        &format!("save high H{i}*C{j}"),
                    );
                    add_p(&mut ins, "rax", &format!("lo H{i}*C{j}"));
                }
            }
        }
        emit(
            &mut ins,
            "mov",
            &format!("r15, [rdi+{}]", 8 * k),
            &format!("load T{k}"),
        );
        emit(&mut ins, "add", "r15, r10", &format!("T{k} + P{k}"));
        emit(&mut ins, "mov", "rsi, 0", "clear P-sum carry accumulator");
        emit(
            &mut ins,
            "adc",
            "rsi, 0",
            &format!("capture T{k}+P{k} carry"),
        );
        emit(
            &mut ins,
            "add",
            "r15, rcx",
            &format!("+ X carry into limb {k}"),
        );
        emit(
            &mut ins,
            "adc",
            "rsi, 0",
            &format!("accumulate X limb {k} carry"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("[rdi+{}], r15", 8 * k),
            &format!("store X{k}"),
        );
        emit(
            &mut ins,
            "mov",
            "rcx, rsi",
            &format!("update X carry after limb {k}"),
        );
    }
    emit(&mut ins, "mov", "r15, [rdi+40]", "load T5");
    emit(&mut ins, "mov", "rsi, 0", "clear overflow capture");
    emit(&mut ins, "add", "r15, rcx", "X5 = T5 + carry into limb 5");
    emit(&mut ins, "adc", "rsi, 0", "capture overflow X >= 2^384");
    emit(&mut ins, "mov", "[rdi+40], r15", "store X5");
    emit(&mut ins, "mov", "r14, rsi", "save overflow flag ov");
    let d = ["r12", "r13", "r15", "r10", "r11", "r8"];
    for i in 0..6 {
        emit(
            &mut ins,
            "mov",
            &format!("{}, [rdi+{}]", d[i], 8 * i),
            &format!("load X{i}"),
        );
        x86_mov_imm(&mut ins, "r9", p_limbs[i], &format!("p limb {i}"));
        if i == 0 {
            emit(&mut ins, "sub", &format!("{}, r9", d[i]), "X0 - p0");
        } else {
            emit(
                &mut ins,
                "sbb",
                &format!("{}, r9", d[i]),
                &format!("X{i} - p{i} - borrow"),
            );
        }
    }
    emit(&mut ins, "mov", "rsi, 0", "clear borrow capture");
    emit(&mut ins, "adc", "rsi, rsi", "borrow = 1 iff X < p");
    emit(&mut ins, "mov", "rbx, 0", "X+C carry initialise");
    for i in 0..6 {
        let dd = d[i];
        let cval = if i < c_limbs.len() { c_limbs[i] } else { 0 };
        emit(
            &mut ins,
            "mov",
            &format!("rcx, [rdi+{}]", 8 * i),
            &format!("load X{i}"),
        );
        emit(&mut ins, "mov", "rdx, rcx", &format!("Z{i} = X{i}"));
        x86_mov_imm(&mut ins, "rbp", cval, &format!("C limb {i}"));
        emit(&mut ins, "add", "rdx, rbp", &format!("Z{i} + C{i}"));
        emit(
            &mut ins,
            "mov",
            "rax, 0",
            &format!("clear Z{i} carry accumulator"),
        );
        emit(&mut ins, "adc", "rax, 0", &format!("capture Z{i} carry"));
        emit(
            &mut ins,
            "add",
            "rdx, rbx",
            &format!("+ X+C carry into limb {i}"),
        );
        emit(&mut ins, "adc", "rax, 0", &format!("accumulate Z{i} carry"));
        emit(&mut ins, "test", "rsi, rsi", "borrow?");
        emit(
            &mut ins,
            "cmovne",
            &format!("{dd}, rcx"),
            &format!("if X<p keep X{i}"),
        );
        emit(&mut ins, "test", "r14, r14", "overflow?");
        emit(
            &mut ins,
            "cmovne",
            &format!("{dd}, rdx"),
            &format!("if overflow use Z{i}"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("[rdi+{}], {dd}", 8 * i),
            &format!("store result limb {i}"),
        );
        if i < 5 {
            emit(
                &mut ins,
                "mov",
                "rbx, rax",
                &format!("update X+C carry after limb {i}"),
            );
        }
    }
    for r in callee_saved.iter().rev() {
        emit(&mut ins, "pop", r, "restore callee-saved");
    }
    emit(&mut ins, "ret", "", "");
    Ok((ins, callee_saved.iter().map(|s| s.to_string()).collect()))
}

pub fn render_arm(symbol: &str, spec: &Spec, ins: &[Ins], task_note: &str) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised forward-Montgomery-conversion development corpus.".to_string(),
        format!("// {task_note}: generated by tools/dev_corpus_tomont_real.py (do not edit)."),
        "//".to_string(),
        format!("// z[0..{}] := (2^{} * a) MOD {}", n - 1, 64 * n, spec.name),
        format!("// modulus = {}", big_decimal(&spec.modulus)),
        "// ABI: x0 = z, x1 = a.".to_string(),
        String::new(),
        ".text".to_string(),
        ".balign 4".to_string(),
        format!(".globl {symbol}"),
        format!(".type {symbol}, %function"),
        format!("{symbol}:"),
    ];
    for (mnemonic, operands, note) in ins {
        let mut text = format!("\t{mnemonic}");
        if !operands.is_empty() {
            text.push_str(&format!("\t{operands}"));
        }
        if !note.is_empty() {
            text.push_str(&format!("\t// {note}"));
        }
        lines.push(text);
    }
    lines.push(format!(".size {symbol}, .-{symbol}"));
    lines.push(String::new());
    lines.push(".section .note.GNU-stack,\"\",%progbits".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_x86(symbol: &str, spec: &Spec, ins: &[Ins], task_note: &str) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised x86_64 forward-Montgomery-conversion development corpus."
            .to_string(),
        format!("// {task_note}: generated by tools/dev_corpus_tomont_real.py (do not edit)."),
        "//".to_string(),
        format!("// z[0..{}] := (2^{} * a) MOD {}", n - 1, 64 * n, spec.name),
        format!("// modulus = {}", big_decimal(&spec.modulus)),
        "// ABI (System V): rdi = z, rsi = a.".to_string(),
        String::new(),
        ".intel_syntax noprefix".to_string(),
        ".text".to_string(),
        ".balign 16".to_string(),
        format!(".globl {symbol}"),
        format!(".type {symbol}, @function"),
        format!("{symbol}:"),
    ];
    for (mnemonic, operands, note) in ins {
        let mut text = format!("\t{mnemonic}");
        if !operands.is_empty() {
            text.push_str(&format!("\t{operands}"));
        }
        if !note.is_empty() {
            text.push_str(&format!("\t// {note}"));
        }
        lines.push(text);
    }
    lines.push(format!(".size {symbol}, .-{symbol}"));
    lines.push(String::new());
    lines.push(".section .note.GNU-stack,\"\",@progbits".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_arm_query(spec: &Spec, executed: usize) -> String {
    let n = spec.n;
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let regs: Vec<String> = (1..30).map(|i| format!("X{i}")).collect();
    let regs = regs.join("; ");
    format!(
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) {symbol}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  bignum_from_memory (z,{n}) s =\n                      (2 EXP {bits} * a) MOD {name})\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        symbol = spec.symbol,
        bits = 64 * n,
        name = spec.name
    )
}

pub fn render_x86_query(
    spec: &Spec,
    symbol: &str,
    entry: usize,
    span: usize,
    end: usize,
) -> String {
    let n = spec.n;
    format!(
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = word (pc + 0x{entry:x}) /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  bignum_from_memory (z,{n}) s =\n                      (2 EXP {bits} * a) MOD {name})\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n                         R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        bits = 64 * n,
        name = spec.name
    )
}

#[derive(Debug, Clone)]
pub struct Routine {
    pub arch: String,
    pub n: usize,
    pub symbol: String,
    pub modulus: ExactInt,
    pub object: String,
    pub json: J,
}

pub fn emit_arm(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = &spec.symbol;
    let ins = if spec.class == "p384_like_multi_limb" {
        arm_p384_instructions(spec)?
    } else {
        arm_p521_instructions(spec)?
    };
    let executed = ins.len() - 1;
    let source = render_arm(symbol, spec, &ins, "T11.115.2");
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_arm_query(spec, executed);
    let q_path = out_dir.join(format!("query_{symbol}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let mut entry = J::obj(vec![
        ("arch", J::str("arm")),
        ("n", J::int(n as i64)),
        ("wid", J::str(&spec.class)),
        ("symbol", J::str(symbol)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        (
            "C_decimal",
            match &spec.c {
                None => J::Null,
                Some(c) => J::str(big_decimal(c)),
            },
        ),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        ("forward_factor_mod_p", J::str(big_decimal(&spec.residue))),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_{symbol}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(&spec.theorem)),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(&spec.exec_name)),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(executed as i64)),
        ("exit_offset", J::int((4 * executed) as i64)),
        ("code_span", J::int((4 * (executed + 1)) as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
    ]);
    if assemble {
        let o_path = out_dir.join(format!("{symbol}.o"));
        crate::tools::dev_corpus_common::run_checked(
            &[
                "clang".to_string(),
                "--target=aarch64-linux-gnu".to_string(),
                "-c".to_string(),
                s_path.to_string_lossy().into_owned(),
                "-o".to_string(),
                o_path.to_string_lossy().into_owned(),
            ],
            None,
        )?;
        let out = crate::tools::dev_corpus_common::run_checked(
            &[
                "llvm-objdump".to_string(),
                "-d".to_string(),
                o_path.to_string_lossy().into_owned(),
            ],
            None,
        )?;
        let dis = crate::tools::dev_corpus_common::parse_arm_disassembly(&out.stdout_lossy());
        entry.insert("object", J::str(format!("{symbol}.o")));
        entry.insert(
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        );
        entry.insert(
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        );
        entry.insert("disasm_instruction_count", J::int(dis.len() as i64));
        entry.insert(
            "disasm_histogram",
            json_histogram(&histogram(dis.iter().map(|(m, _)| m.clone()))),
        );
        if dis.len() != ins.len() {
            return Err(format!(
                "ARM {symbol}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
    }
    Ok(Routine {
        arch: "arm".to_string(),
        n,
        symbol: symbol.clone(),
        modulus: spec.modulus.clone(),
        object: format!("{symbol}.o"),
        json: entry,
    })
}

pub fn emit_x86(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = &spec.symbol;
    let (ins, _callee) = x86_p384_instructions(spec)?;
    if !assemble {
        return Err(
            "x86 tomont-real generation requires --assemble for layout-derived query offsets"
                .to_string(),
        );
    }
    let source = render_x86(symbol, spec, &ins, "T11.115.2");
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let o_path = out_dir.join(format!("{symbol}.o"));
    crate::tools::dev_corpus_common::run_checked(
        &[
            "clang".to_string(),
            "--target=x86_64-linux-gnu".to_string(),
            "-c".to_string(),
            s_path.to_string_lossy().into_owned(),
            "-o".to_string(),
            o_path.to_string_lossy().into_owned(),
        ],
        None,
    )?;
    let out = crate::tools::dev_corpus_common::run_checked(
        &[
            "llvm-objdump".to_string(),
            "-d".to_string(),
            "--x86-asm-syntax=intel".to_string(),
            o_path.to_string_lossy().into_owned(),
        ],
        None,
    )?;
    let decoded = parse_x86_disassembly(&out.stdout_lossy());
    if decoded.len() != ins.len() {
        return Err(format!(
            "x86 {symbol}: disassembly has {} instructions, source has {}",
            decoded.len(),
            ins.len()
        ));
    }
    if decoded.last().map(|s| s.mnemonic.as_str()) != Some("ret") {
        return Err(format!("x86 {symbol}: final instruction is not ret"));
    }
    let layout = x86_layout(&decoded, "x86: no ret")?;
    let query = render_x86_query(spec, symbol, layout.entry, layout.span, layout.end);
    let q_path = out_dir.join(format!("query_{symbol}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let entry = J::obj(vec![
        ("arch", J::str("x86")),
        ("n", J::int(n as i64)),
        ("wid", J::str(&spec.class)),
        ("symbol", J::str(symbol)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        (
            "C_decimal",
            match &spec.c {
                None => J::Null,
                Some(c) => J::str(big_decimal(c)),
            },
        ),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        ("forward_factor_mod_p", J::str(big_decimal(&spec.residue))),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_{symbol}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(&spec.theorem)),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(&spec.exec_name)),
        ("code_entry", J::int(layout.entry as i64)),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(layout.executed as i64)),
        ("exit_offset", J::int(layout.end as i64)),
        ("code_span", J::int(layout.span as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
        ("object", J::str(format!("{symbol}.o"))),
        (
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ),
        (
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ),
        ("disasm_instruction_count", J::int(decoded.len() as i64)),
        (
            "disasm_histogram",
            json_histogram(&histogram(decoded.iter().map(|s| s.mnemonic.clone()))),
        ),
    ]);
    Ok(Routine {
        arch: "x86".to_string(),
        n,
        symbol: symbol.clone(),
        modulus: spec.modulus.clone(),
        object: format!("{symbol}.o"),
        json: entry,
    })
}

pub fn selfcheck_arm(entries: &[Routine], out_dir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(1152);
    let mut failures = 0i64;
    for entry in entries {
        if entry.arch != "arm" {
            continue;
        }
        let n = entry.n;
        let obj = out_dir.join(&entry.object);
        let ins = match crate::tools::dev_corpus_common::disassemble_arm(&obj) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let p = entry.modulus.clone();
        let r = big_pow2((64 * n) as u64);
        let mut set: std::collections::BTreeSet<ExactInt> = std::collections::BTreeSet::new();
        for a in [
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            p.sub(&big_from_u64(2)),
            p.sub(&big_from_u64(1)),
            p.clone(),
            p.add(&big_from_u64(1)),
            r.sub(&big_from_u64(1)),
            r.sub(&big_from_u64(2)),
            r.floor_div(&big_from_u64(2)),
        ] {
            if !a.is_negative() && a < r {
                set.insert(a);
            }
        }
        let mut cases: Vec<ExactInt> = set.into_iter().collect();
        for _ in 0..trials {
            cases.push(rng.rand_below(&r));
        }
        let mut ok = 0i64;
        for a in &cases {
            let got = match simulate_arm_tomont_real(&ins, n, a, 0x20000, 0x10000) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let want = big_mod_mul(&r, a, &p);
            if got == want {
                ok += 1;
            } else {
                failures += 1;
                println!(
                    "ARM {} MISMATCH a={} got={} want={}",
                    entry.symbol,
                    big_hex(a),
                    big_hex(&got),
                    big_hex(&want)
                );
                break;
            }
        }
        println!(
            "tomont-real arm n={n} symbol={} instructions={} cases={} ok={ok}",
            entry.symbol,
            ins.len(),
            cases.len()
        );
    }
    if failures != 0 {
        1
    } else {
        0
    }
}

fn simulate_arm_tomont_real(
    instructions: &[(String, String)],
    n: usize,
    a: &ExactInt,
    in_ptr: i64,
    out_ptr: i64,
) -> Result<ExactInt, String> {
    let mut machine = ArmMachine::new();
    machine.set_reg(0, out_ptr as u64);
    machine.set_reg(1, in_ptr as u64);
    machine.load_input(in_ptr, a, n);
    machine.execute(instructions)?;
    Ok(machine.output(out_ptr, n))
}

pub fn selfcheck_x86(entries: &[Routine], out_dir: &Path, workdir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(1152);
    let x86_entries: Vec<&Routine> = entries.iter().filter(|e| e.arch == "x86").collect();
    if x86_entries.is_empty() {
        return 0;
    }
    let mut lines: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "typedef void (*fn_t)(uint64_t *, const uint64_t *);".to_string(),
    ];
    for entry in &x86_entries {
        lines.push(format!(
            "extern void {}(uint64_t *, const uint64_t *);",
            entry.symbol
        ));
    }
    lines.push("int main(void) {".to_string());
    lines.push("  int rc = 0;".to_string());
    for entry in &x86_entries {
        let n = entry.n;
        let p = entry.modulus.clone();
        let r = big_pow2((64 * n) as u64);
        let mut set: std::collections::BTreeSet<ExactInt> = std::collections::BTreeSet::new();
        for a in [
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            p.sub(&big_from_u64(2)),
            p.sub(&big_from_u64(1)),
            p.clone(),
            p.add(&big_from_u64(1)),
            r.sub(&big_from_u64(1)),
            r.sub(&big_from_u64(2)),
            r.floor_div(&big_from_u64(2)),
        ] {
            if !a.is_negative() && a < r {
                set.insert(a);
            }
        }
        let mut cases: Vec<ExactInt> = set.into_iter().collect();
        for _ in 0..trials {
            cases.push(rng.rand_below(&r));
        }
        let exp: Vec<ExactInt> = cases.iter().map(|a| big_mod_mul(a, &r, &p)).collect();
        let instr = entry
            .json
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        lines.push("  {".to_string());
        lines.push(format!("    uint64_t cases[{}][{n}] = {{", cases.len()));
        for a in &cases {
            let limbs = big_limbs_u64(a, n);
            lines.push(format!(
                "      {{{}}},",
                limbs
                    .iter()
                    .map(|x| format!("{x}ULL"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        lines.push("    };".to_string());
        lines.push(format!("    uint64_t expect[{}][{n}] = {{", exp.len()));
        for v in &exp {
            let limbs = big_limbs_u64(v, n);
            lines.push(format!(
                "      {{{}}},",
                limbs
                    .iter()
                    .map(|x| format!("{x}ULL"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        lines.push("    };".to_string());
        lines.push("    uint64_t a[16], z[18];".to_string());
        lines.push("    for (size_t c = 0; c < sizeof(cases)/sizeof(cases[0]); c++) {".to_string());
        lines.push(format!(
            "      for (uint64_t i = 0; i < {n}; i++) a[i] = cases[c][i];"
        ));
        lines.push(format!(
            "      for (uint64_t i = 0; i < {}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;",
            n + 2
        ));
        lines.push(format!("      {}(z, a);", entry.symbol));
        lines.push("      int good = 1;".to_string());
        lines.push(format!(
            "      for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[c][i]) good = 0;"
        ));
        lines.push(format!(
            "      for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[c][i]) good = 0;"
        ));
        lines.push(format!(
            "      if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{}] != 0xDEADBEEFCAFEBABEULL) good = 0;",
            n + 1
        ));
        lines.push(format!(
            "      if (!good) {{ printf(\"FAIL {} case=%zu\\n\", c); rc = 1; break; }}",
            entry.symbol
        ));
        lines.push("    }".to_string());
        lines.push(format!(
            "    printf(\"tomont-real x86 n={n} symbol={} instructions={instr} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0]));",
            entry.symbol
        ));
        lines.push("  }".to_string());
    }
    lines.push("  return rc;".to_string());
    lines.push("}".to_string());
    let objects: Vec<String> = x86_entries
        .iter()
        .map(|e| out_dir.join(&e.object).to_string_lossy().into_owned())
        .collect();
    let output = match crate::tools::dev_corpus_common::build_and_run_c(
        workdir,
        "tomont_real_harness.c",
        &(lines.join("\n") + "\n"),
        None,
        &objects,
        "tomont_real_harness",
        &[],
    ) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    print!("{}", output.stdout_lossy());
    eprint!("{}", output.stderr_lossy());
    output.exit_code.unwrap_or(1)
}

enum Args {
    Help,
    Run {
        assemble: bool,
        selfcheck: bool,
        trials: usize,
        out: PathBuf,
        x86_workdir: PathBuf,
    },
}

fn parse_args(argv: &[String]) -> Result<Args, (i32, String)> {
    let mut assemble = false;
    let mut selfcheck = false;
    let mut trials: usize = 16;
    let root = repo_root();
    let mut out = root.join("research/dev-corpus/tomont-real");
    let mut x86_workdir = root.join(".bench/t111152/tomont_real_x86");
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--assemble" {
            assemble = true;
            i += 1;
        } else if arg == "--selfcheck" {
            selfcheck = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            return Ok(Args::Help);
        } else if arg == "--trials" || arg == "--out" || arg == "--x86-workdir" {
            if i + 1 >= argv.len() {
                return Err((2, format!("argument {arg}: expected one argument")));
            }
            let value = argv[i + 1].clone();
            i += 2;
            match arg {
                "--trials" => {
                    trials = value.parse::<i64>().map_err(|_| {
                        (
                            2,
                            format!("argument --trials: invalid int value: '{value}'"),
                        )
                    })? as usize
                }
                "--out" => out = PathBuf::from(value),
                _ => x86_workdir = PathBuf::from(value),
            }
        } else if let Some(value) = arg.strip_prefix("--trials=") {
            trials = value.parse::<i64>().map_err(|_| {
                (
                    2,
                    format!("argument --trials: invalid int value: '{value}'"),
                )
            })? as usize;
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out=") {
            out = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--x86-workdir=") {
            x86_workdir = PathBuf::from(value);
            i += 1;
        } else {
            return Err((2, format!("unrecognized arguments: {arg}")));
        }
    }
    Ok(Args::Run {
        assemble,
        selfcheck,
        trials,
        out,
        x86_workdir,
    })
}

pub fn run_cli(argv: &[String]) -> i32 {
    let (assemble, selfcheck, trials, out_dir, x86_workdir) = match parse_args(argv) {
        Ok(Args::Help) => {
            println!("usage: dev_corpus_tomont_real [--assemble] [--selfcheck] [--trials N] [--out DIR] [--x86-workdir DIR]");
            return 0;
        }
        Ok(Args::Run {
            assemble,
            selfcheck,
            trials,
            out,
            x86_workdir,
        }) => (assemble, selfcheck, trials, out, x86_workdir),
        Err((code, message)) => {
            eprintln!("dev_corpus_tomont_real: error: {message}");
            return code;
        }
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_tomont_real: {e}");
        return 1;
    }
    let specs = modulus_specs();
    let mut entries = Vec::new();
    for spec in &specs {
        let result = if spec.arch == "arm" {
            emit_arm(spec, &out_dir, assemble)
        } else {
            emit_x86(spec, &out_dir, assemble)
        };
        match result {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let manifest = J::obj(vec![
        ("task", J::str("T11.115.2")),
        (
            "scheme",
            J::str("private synthetic real forward Montgomery conversion"),
        ),
        (
            "modulus_family",
            J::str("p384-like pseudo-Mersenne and p521-like shift"),
        ),
        (
            "modulus_source",
            J::str("approved X25_defs generic definitions (p_384, p_521); no private modulus helper module"),
        ),
        (
            "widths",
            J::arr(entries.iter().map(|e| e.json.clone()).collect()),
        ),
    ]);
    let manifest_path = out_dir.join("manifest.json");
    if let Err(e) = fs::write(
        &manifest_path,
        format!("{}\n", manifest.dumps_pretty(2, false, true)),
    ) {
        eprintln!("cannot write {}: {e}", manifest_path.display());
        return 1;
    }
    let sealed_tasks: Vec<J> = entries
        .iter()
        .map(|e| {
            let object_sha = e
                .json
                .get("object_sha256")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let query_sha = e
                .json
                .get("query_sha256")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let query_name = e
                .json
                .get("query")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let theorem = e
                .json
                .get("theorem")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            J::obj(vec![
                ("arch", J::str(&e.arch)),
                ("task", J::str(format!("{}.{}.{theorem}", e.arch, e.symbol))),
                ("object_path", J::str(&e.object)),
                ("object_sha256", J::str(object_sha)),
                ("statement_path", J::str(query_name)),
                ("statement_sha256", J::str(query_sha)),
                ("status", J::str("valid")),
            ])
        })
        .collect();
    let sealed = J::obj(vec![
        ("protocol", J::str("tekmerion-sealed")),
        ("version", J::int(1)),
        (
            "source_queries",
            J::str("research/dev-corpus/tomont-real/ query files"),
        ),
        (
            "source_targets",
            J::str(
                "private synthetic real forward-Montgomery dev corpus (tools/dev_corpus_tomont_real.py)",
            ),
        ),
        ("synthetic", J::bool(true)),
        ("tasks", J::arr(sealed_tasks)),
    ]);
    if let Err(e) = fs::write(
        out_dir.join("sealed-manifest.json"),
        format!("{}\n", sealed.dumps_pretty(2, false, true)),
    ) {
        eprintln!("{e}");
        return 1;
    }
    println!(
        "wrote {} ({} routines)",
        manifest_path.display(),
        entries.len()
    );
    for e in &entries {
        let instr = e
            .json
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0);
        let exec = e
            .json
            .get("executed")
            .and_then(|v| match v {
                J::Int(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0);
        let span = e
            .json
            .get("code_span")
            .and_then(|v| match v {
                J::Int(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0);
        let exit = e
            .json
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0);
        println!(
            "  {:<3} n={} {} instr={} exec={} span=0x{:x} exit=0x{:x}",
            e.arch, e.n, e.symbol, instr, exec, span, exit
        );
    }
    if selfcheck {
        let rc_arm = selfcheck_arm(&entries, &out_dir, trials);
        let rc_x86 = selfcheck_x86(&entries, &out_dir, &x86_workdir, trials);
        return if rc_arm != 0 || rc_x86 != 0 { 1 } else { 0 };
    }
    0
}
