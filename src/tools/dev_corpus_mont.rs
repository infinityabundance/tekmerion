//! Native port of `tools/dev_corpus_mont.py` (T11.131.6d).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::exact_int::ExactInt;
use crate::tools::corpus_util::{mod_inverse_u64, BigUint};
use crate::tools::dev_corpus_common::big_mod;
pub use crate::tools::dev_corpus_common::Ins;
use crate::tools::dev_corpus_common::{
    big_decimal, big_from_u64, big_hex, big_hex_digits, big_is_odd, big_limbs_u64, big_mod_inv,
    big_mod_mul, big_pow2, big_to_low_u64, emit as emit_ins, histogram, histogram_ins,
    json_histogram, parse_arm_disassembly, parse_x86_disassembly, x86_layout, ArmMachine, Rng,
    MASK64,
};
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const SPECIAL_WIDTHS_BASE: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const SPECIAL_WIDTHS: [usize; 3] = [5, 6, 7];
pub const X86_WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const MONTMUL_WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const MADD_WIDTHS: [usize; 1] = [4];
pub const X86_POOL: [&str; 9] = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rbx"];
pub const X86_CALLEE_SAVED: [&str; 6] = ["rbx", "rbp", "r12", "r13", "r14", "r15"];
pub const X86_P384_K1: u64 = 0xffff_ffff_0000_0001;
pub const X86_P384_K2: u64 = 0x0000_0000_ffff_ffff;

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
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

#[derive(Debug, Clone)]
pub struct Spec {
    pub n: usize,
    pub name: String,
    pub modulus: ExactInt,
    pub c: ExactInt,
    pub small_c: Option<u64>,
    pub m: u64,
    pub r: ExactInt,
    pub variant: Option<String>,
    pub family: Option<String>,
}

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
    let p = ExactInt::from_decimal(&modulus).ok_or_else(|| "internal: bad modulus".to_string())?;
    if !big_is_odd(&p) {
        return Err("internal: modulus must be odd".to_string());
    }

    if (big_to_low_u64(&p).wrapping_mul(m)) & MASK64 != MASK64 {
        return Err("internal: p*m != -1 mod 2^64".to_string());
    }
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

fn base_spec(n: usize) -> Result<Spec, String> {
    let bt = modulus_constants(n)?;
    Ok(Spec {
        n: bt.n,
        name: bt.name,
        modulus: ExactInt::from_decimal(&bt.modulus)
            .ok_or_else(|| "internal: modulus".to_string())?,
        c: big_from_u64(bt.c),
        small_c: Some(bt.small_c),
        m: bt.m,
        r: ExactInt::from_decimal(&bt.r).ok_or_else(|| "internal: R".to_string())?,
        variant: None,
        family: None,
    })
}

pub fn special_modulus_constants(n: usize, tag: &str) -> Result<Spec, String> {
    let c: u64 = match tag {
        "s32" => (1u64 << 32) + 1,
        "s15" => (1u64 << 32) + (1u64 << 15) + 1,
        _ => return Err(format!("unknown special variant {tag:?}")),
    };
    let small_c = c - (1u64 << 32);
    let p = big_pow2((64 * n) as u64).sub(&big_from_u64(c));
    let m = mod_inverse_u64(c).map_err(|e| format!("internal: {e}"))?;
    if !big_is_odd(&p) {
        return Err("internal: special modulus must be odd".to_string());
    }
    if (c.wrapping_mul(m)) & MASK64 != 1 || (big_to_low_u64(&p).wrapping_mul(m)) & MASK64 != MASK64
    {
        return Err("internal: special Montgomery constants inconsistent".to_string());
    }
    Ok(Spec {
        n,
        name: format!("p_dev_sf{tag}_n{n}"),
        modulus: p,
        c: big_from_u64(c),
        small_c: Some(small_c),
        m,
        r: big_pow2((64 * n) as u64),
        variant: Some(tag.to_string()),
        family: None,
    })
}

pub fn x86_special_constants(n: usize) -> Result<Spec, String> {
    let c = big_pow2(128)
        .add(&big_pow2(96))
        .sub(&big_pow2(32))
        .add(&big_from_u64(1));
    let p = big_pow2((64 * n) as u64).sub(&c);
    let c_low = big_to_low_u64(&c);
    let m = mod_inverse_u64(c_low).map_err(|e| format!("internal: {e}"))?;
    if m != (1u64 << 32) + 1 {
        return Err("internal: special-form multiplier is not 2^32 + 1".to_string());
    }
    if !big_is_odd(&p) || c >= big_pow2((64 * n) as u64) {
        return Err("internal: special-form modulus shape is invalid".to_string());
    }
    if (c_low.wrapping_mul(m)) & MASK64 != 1
        || (big_to_low_u64(&p).wrapping_mul(m)) & MASK64 != MASK64
    {
        return Err("internal: special-form Montgomery constants inconsistent".to_string());
    }
    Ok(Spec {
        n,
        name: format!("p_dev_sfx_n{n}"),
        modulus: p,
        c,
        small_c: None,
        m,
        r: big_pow2((64 * n) as u64),
        variant: None,
        family: Some("special_p384".to_string()),
    })
}

// ---------------------------------------------------------------------------
// ARM demont builder
// ---------------------------------------------------------------------------

pub fn build_instructions(n: usize, m: u64, small_c: u64) -> Vec<Ins> {
    let d = |i: usize| format!("x{}", 2 + i);
    let t = format!("x{}", n + 2);
    let w = format!("x{}", n + 3);
    let c = format!("x{}", n + 4);
    let mut ins: Vec<Ins> = Vec::new();
    let mut emit = |m_: &str, o_: &str, n_: &str| {
        ins.push((m_.to_string(), o_.to_string(), n_.to_string()));
    };
    let mut i = 0usize;
    while i + 1 < n {
        let off = 8 * i;
        let mem = if off == 0 {
            "[x1]".to_string()
        } else {
            format!("[x1, #0x{off:x}]")
        };
        emit(
            "ldp",
            &format!("{}, {}, {mem}", d(i), d(i + 1)),
            "input limbs",
        );
        i += 2;
    }
    if i < n {
        let off = 8 * i;
        emit(
            "ldr",
            &format!("{}, [x1, #0x{off:x}]", d(i)),
            "input limb (odd width)",
        );
    }
    let chunks: Vec<u64> = (0..4).map(|k| (m >> (16 * k)) & 0xFFFF).collect();
    emit(
        "movz",
        &format!("{w}, #0x{:x}", chunks[0]),
        "w = m = -p^-1 mod 2^64",
    );
    for k in 1..4 {
        emit(
            "movk",
            &format!("{w}, #0x{:x}, lsl #{}", chunks[k], 16 * k),
            "",
        );
    }
    emit("mov", &format!("{c}, #0x{small_c:x}"), "c = C = 2^64n - p");
    emit("orr", &format!("{c}, {c}, #0x100000000"), "");
    for i in 0..n.saturating_sub(1) {
        emit(
            "mul",
            &format!("{}, {w}, {}", d(i), d(i)),
            &format!("u_{i} = m*d_{i}"),
        );
        emit(
            "umulh",
            &format!("{t}, {}, {c}", d(i)),
            &format!("high(u_{i}*C)"),
        );
        let op = if i == 0 { "subs" } else { "sbcs" };
        emit(op, &format!("{}, {}, {t}", d(i + 1), d(i + 1)), "");
    }
    emit(
        "mul",
        &format!("{}, {w}, {}", d(n - 1), d(n - 1)),
        &format!("u_{} = m*d_{}", n - 1, n - 1),
    );
    emit(
        "umulh",
        &format!("{t}, {}, {c}", d(n - 1)),
        &format!("high(u_{}*C)", n - 1),
    );
    emit(
        "sbcs",
        &format!("{}, {}, {t}", d(0), d(0)),
        "fold the last high word into u_0",
    );
    for j in 1..n.saturating_sub(1) {
        emit("sbcs", &format!("{}, {}, xzr", d(j), d(j)), "");
    }
    emit("sbc", &format!("{}, {}, xzr", d(n - 1), d(n - 1)), "");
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
            &format!("{}, {}, {mem}", d(i), d(i + 1)),
            "result limbs",
        );
        i += 2;
    }
    if i < n {
        let off = 8 * i;
        emit(
            "str",
            &format!("{}, [x0, #0x{off:x}]", d(i)),
            "result limb (odd width)",
        );
    }
    emit("ret", "", "");
    ins
}

pub fn render_assembly(spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised Montgomery reduction development corpus.".to_string(),
        "// T11.99.6: generated by tools/dev_corpus_mont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!(
            "// z[0..{}] := a * 2^(-{}) MOD {}",
            n - 1,
            64 * n,
            spec.name
        ),
        format!(
            "// with {} = 2^{} - 0x{},",
            spec.name,
            64 * n,
            big_hex_digits(&spec.c)
        ),
        format!(
            "// C = 0x{} (odd), m = C^-1 MOD 2^64 = 0x{:x}.",
            big_hex_digits(&spec.c),
            spec.m
        ),
        "//".to_string(),
        "// ABI: x0 = z, x1 = a.  p256k1-style multiplier fold, one".to_string(),
        "// mul/umulh pair per limb.".to_string(),
        String::new(),
        ".text".to_string(),
        ".balign 4".to_string(),
        format!(".globl bignum_demont_dev_n{n}"),
        format!(".type bignum_demont_dev_n{n}, %function"),
        format!("bignum_demont_dev_n{n}:"),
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
    lines.push(format!(
        ".size bignum_demont_dev_n{n}, .-bignum_demont_dev_n{n}"
    ));
    lines.push(String::new());
    lines.push(".section .note.GNU-stack,\"\",%progbits".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_query(spec: &Spec, executed: usize) -> String {
    let n = spec.n;
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let regs: Vec<String> = (0..(n + 3)).map(|i| format!("X{}", 2 + i)).collect();
    let regs = regs.join("; ");
    format!(
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) bignum_demont_dev_n{n}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (inverse_mod {name} (2 EXP {bits}) * a) MOD {name}))\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name,
        bits = 64 * n
    )
}

pub fn render_dev_moduli(specs: &[Spec]) -> String {
    let mut lines = vec![
        "(* T11.99.6 private development-corpus modulus constants.".to_string(),
        "   Generated by tools/dev_corpus_mont.py.  Each is an odd modulus".to_string(),
        "   p = 2^(64n) - C, so R = 2^(64n) is invertible modulo p. *)".to_string(),
        "open Hol_lib;;".to_string(),
        String::new(),
    ];
    for spec in specs {
        lines.push(format!(
            "let {} = new_definition `{} = {}`;;",
            spec.name,
            spec.name,
            big_decimal(&spec.modulus)
        ));
    }
    lines.push(String::new());
    lines.push(
        "(* T11.101.11: the generic double-sum product lemma.  Proved once here so\n   every montmul corpus width shares the product-assembly instance.  The\n   num form is the deliverable; the real form is the one the corpus goal\n   (which is real-valued) rewrites with. *)"
            .to_string(),
    );
    lines.push(
        "let NSUM_MUL_NSUM = prove(\n  `!s (f:A->num) t (g:B->num).\n      nsum s f * nsum t g = nsum s (\\i. nsum t (\\j. f i * g j))`,\n  REPEAT GEN_TAC THEN\n  REWRITE_TAC[GSYM NSUM_RMUL] THEN\n  MATCH_MP_TAC NSUM_EQ THEN\n  REWRITE_TAC[NSUM_LMUL]);;"
            .to_string(),
    );
    lines.push(
        "let NSUM_MUL_NSUM_WEIGHTED = prove(\n  `!s t (f:num->num) (g:num->num) B.\n      nsum s (\\i. B EXP i * f i) * nsum t (\\j. B EXP j * g j) =\n      nsum s (\\i. nsum t (\\j. f i * g j * B EXP (i + j)))`,\n  REPEAT GEN_TAC THEN\n  REWRITE_TAC[GSYM NSUM_RMUL] THEN\n  MATCH_MP_TAC NSUM_EQ THEN REPEAT STRIP_TAC THEN\n  REWRITE_TAC[GSYM NSUM_LMUL] THEN\n  MATCH_MP_TAC NSUM_EQ THEN REPEAT STRIP_TAC THEN\n  REWRITE_TAC[GSYM EXP_ADD; MULT_AC]);;"
            .to_string(),
    );
    lines.push(
        "let SUM_MUL_SUM = prove(\n  `!s (f:A->real) t (g:B->real).\n      sum s f * sum t g = sum s (\\i. sum t (\\j. f i * g j))`,\n  REPEAT GEN_TAC THEN\n  REWRITE_TAC[GSYM SUM_RMUL] THEN\n  MATCH_MP_TAC SUM_EQ THEN\n  REWRITE_TAC[SUM_LMUL]);;"
            .to_string(),
    );
    lines.push(
        "let SUM_MUL_SUM_WEIGHTED = prove(\n  `!s t (f:num->real) (g:num->real) B.\n      sum s (\\i. B pow i * f i) * sum t (\\j. B pow j * g j) =\n      sum s (\\i. sum t (\\j. f i * g j * B pow (i + j)))`,\n  REPEAT GEN_TAC THEN\n  REWRITE_TAC[GSYM SUM_RMUL] THEN\n  MATCH_MP_TAC SUM_EQ THEN REPEAT STRIP_TAC THEN\n  REWRITE_TAC[GSYM SUM_LMUL] THEN\n  MATCH_MP_TAC SUM_EQ THEN REPEAT STRIP_TAC THEN\n  REWRITE_TAC[GSYM REAL_POW_ADD; REAL_MUL_AC]);;"
            .to_string(),
    );
    lines.push(String::new());
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// x86 demont builders
// ---------------------------------------------------------------------------

pub fn x86_build_legacy(n: usize, m: u64, c: u64) -> Vec<Ins> {
    let w = &X86_POOL[..n];
    let used: Vec<&str> = X86_CALLEE_SAVED
        .iter()
        .copied()
        .filter(|r| w.contains(r) || *r == "rbp")
        .collect();
    let mut ins = Vec::new();
    let mem = |base: &str, off: usize| -> String {
        if off == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}+{off}]")
        }
    };
    for r in &used {
        emit_ins(&mut ins, "push", r, "save callee-saved");
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", w[i], mem("rsi", 8 * i)),
            "input limb",
        );
    }
    emit_ins(
        &mut ins,
        "movabs",
        &format!("rsi, 0x{m:x}"),
        "w = m = C^-1 mod 2^64",
    );
    emit_ins(
        &mut ins,
        "movabs",
        &format!("rbp, 0x{c:x}"),
        "C = 2^(64n) - p",
    );
    emit_ins(&mut ins, "xor", "rcx, rcx", "borrow = 0");
    for i in 0..n - 1 {
        emit_ins(
            &mut ins,
            "mov",
            &format!("rax, {}", w[i]),
            &format!("rax = d_{i}"),
        );
        emit_ins(
            &mut ins,
            "imul",
            "rax, rsi",
            &format!("u_{i} = m*d_{i} (low)"),
        );
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, rax", w[i]),
            &format!("d_{i} := u_{i}"),
        );
        emit_ins(&mut ins, "mul", "rbp", &format!("rdx:rax = u_{i}*C"));
        emit_ins(&mut ins, "neg", "rcx", "CF = borrow");
        emit_ins(
            &mut ins,
            "sbb",
            &format!("{}, rdx", w[i + 1]),
            &format!("d_{} -= high(u_{i}*C)", i + 1),
        );
        emit_ins(&mut ins, "sbb", "rcx, rcx", "capture borrow");
    }
    emit_ins(
        &mut ins,
        "mov",
        &format!("rax, {}", w[n - 1]),
        &format!("rax = d_{}", n - 1),
    );
    emit_ins(
        &mut ins,
        "imul",
        "rax, rsi",
        &format!("u_{} = m*d_{} (low)", n - 1, n - 1),
    );
    emit_ins(
        &mut ins,
        "mov",
        &format!("{}, rax", w[n - 1]),
        &format!("d_{} := u_{}", n - 1, n - 1),
    );
    emit_ins(&mut ins, "mul", "rbp", &format!("rdx:rax = u_{}*C", n - 1));
    emit_ins(&mut ins, "neg", "rcx", "CF = borrow");
    emit_ins(
        &mut ins,
        "sbb",
        &format!("{}, rdx", w[0]),
        "wrap: d_0 -= high(u_{n-1}*C)",
    );
    for j in 1..n {
        emit_ins(
            &mut ins,
            "sbb",
            &format!("{}, 0", w[j]),
            "propagate terminal borrow",
        );
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", mem("rdi", 8 * i), w[i]),
            "result limb",
        );
    }
    for r in used.iter().rev() {
        emit_ins(&mut ins, "pop", r, "restore callee-saved");
    }
    emit_ins(&mut ins, "ret", "", "");
    ins
}

pub fn x86_build_adx(n: usize, m: u64, c: u64) -> Vec<Ins> {
    let w = &X86_POOL[..n];
    let used: Vec<&str> = X86_CALLEE_SAVED
        .iter()
        .copied()
        .filter(|r| w.contains(r) || *r == "rbp")
        .collect();
    let mut ins = Vec::new();
    let mem = |base: &str, off: usize| -> String {
        if off == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}+{off}]")
        }
    };
    for r in &used {
        emit_ins(&mut ins, "push", r, "save callee-saved");
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", w[i], mem("rsi", 8 * i)),
            "input limb",
        );
    }
    emit_ins(
        &mut ins,
        "movabs",
        &format!("rsi, 0x{m:x}"),
        "w = m = C^-1 mod 2^64",
    );
    emit_ins(
        &mut ins,
        "movabs",
        &format!("rbp, 0x{c:x}"),
        "C = 2^(64n) - p",
    );
    let product = |ins: &mut Vec<Ins>, i: usize| {
        emit_ins(
            ins,
            "mov",
            &format!("rdx, {}", w[i]),
            &format!("rdx = d_{i}"),
        );
        emit_ins(ins, "mulx", "rcx, rax, rsi", &format!("u_{i} = m*d_{i}"));
        emit_ins(
            ins,
            "mov",
            &format!("{}, rax", w[i]),
            &format!("d_{i} := u_{i}"),
        );
        emit_ins(ins, "mov", "rdx, rax", "rdx = u");
        emit_ins(ins, "mulx", "rcx, rax, rbp", &format!("high(u_{i}*C)"));
        emit_ins(ins, "not", "rcx", "~high for the carry-subtract");
    };
    product(&mut ins, 0);
    emit_ins(&mut ins, "stc", "", "carry-in = 1 (no borrow)");
    emit_ins(
        &mut ins,
        "adcx",
        &format!("{}, rcx", w[1]),
        "d_1 -= high(u_0*C)",
    );
    for i in 1..n - 1 {
        product(&mut ins, i);
        emit_ins(
            &mut ins,
            "adcx",
            &format!("{}, rcx", w[i + 1]),
            &format!("d_{} -= high(u_{i}*C)", i + 1),
        );
    }
    product(&mut ins, n - 1);
    emit_ins(
        &mut ins,
        "adcx",
        &format!("{}, rcx", w[0]),
        "wrap: d_0 -= high(u_{n-1}*C)",
    );
    emit_ins(&mut ins, "cmc", "", "CF := pending borrow");
    for j in 1..n {
        emit_ins(
            &mut ins,
            "sbb",
            &format!("{}, 0", w[j]),
            "propagate terminal borrow",
        );
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", mem("rdi", 8 * i), w[i]),
            "result limb",
        );
    }
    for r in used.iter().rev() {
        emit_ins(&mut ins, "pop", r, "restore callee-saved");
    }
    emit_ins(&mut ins, "ret", "", "");
    ins
}

pub fn x86_build_special(n: usize, _c: &ExactInt) -> Vec<Ins> {
    let mut win: Vec<String> = X86_POOL[..n].iter().map(|s| s.to_string()).collect();
    if n == 4 {
        win = vec![
            "r8".to_string(),
            "r9".to_string(),
            "r10".to_string(),
            "rbx".to_string(),
        ];
    }
    let used: Vec<String> = X86_CALLEE_SAVED
        .iter()
        .filter(|r| win.iter().any(|w| w == *r))
        .map(|s| s.to_string())
        .collect();
    let mut ins = Vec::new();
    let mem = |base: &str, off: usize| -> String {
        if off == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}+{off}]")
        }
    };
    for r in &used {
        emit_ins(&mut ins, "push", r, "save callee-saved");
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", win[i], mem("rsi", 8 * i)),
            "input limb",
        );
    }
    for _ in 0..n {
        let d = win.clone();
        emit_ins(&mut ins, "mov", &format!("rdx, {}", d[0]), "q = d_0");
        emit_ins(&mut ins, "shl", "rdx, 32", "q << 32");
        emit_ins(
            &mut ins,
            "add",
            &format!("rdx, {}", d[0]),
            "q = d_0 + (d_0 << 32)",
        );
        emit_ins(&mut ins, "xor", "rsi, rsi", "high word of (C*q)>>64 = 0");
        emit_ins(
            &mut ins,
            "movabs",
            &format!("rax, 0x{X86_P384_K1:x}"),
            "K1 = 2^64 - 2^32 + 1",
        );
        emit_ins(&mut ins, "mulx", "rax, rcx, rax", "q*K1 -> rax:rcx");
        emit_ins(&mut ins, "mov", "ecx, 0xffffffff", "K2 = 2^32 - 1");
        emit_ins(
            &mut ins,
            "mulx",
            &format!("rcx, {}, rcx", d[0]),
            "q*K2 -> rcx:d_0",
        );
        emit_ins(
            &mut ins,
            "adc",
            &format!("rax, {}", d[0]),
            "low word of (C*q)>>64",
        );
        emit_ins(&mut ins, "adc", "rcx, rdx", "middle word");
        emit_ins(&mut ins, "adc", "rsi, 0", "high word");
        emit_ins(&mut ins, "sub", &format!("{}, rax", d[1]), "d_1 -= P_0");
        emit_ins(&mut ins, "sbb", &format!("{}, rcx", d[2]), "d_2 -= P_1");
        emit_ins(&mut ins, "sbb", &format!("{}, rsi", d[3]), "d_3 -= P_2");
        for j in 4..n {
            emit_ins(&mut ins, "sbb", &format!("{}, 0", d[j]), "propagate borrow");
        }
        emit_ins(&mut ins, "mov", &format!("{}, rdx", d[0]), "top = q");
        emit_ins(&mut ins, "sbb", &format!("{}, 0", d[0]), "top -= borrow");
        let first = win.remove(0);
        win.push(first);
    }
    for i in 0..n {
        emit_ins(
            &mut ins,
            "mov",
            &format!("{}, {}", mem("rdi", 8 * i), win[i]),
            "result limb",
        );
    }
    for r in used.iter().rev() {
        emit_ins(&mut ins, "pop", r, "restore callee-saved");
    }
    emit_ins(&mut ins, "ret", "", "");
    ins
}

pub fn render_x86_assembly(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised x86_64 Montgomery development corpus.".to_string(),
        "// XCII.587: generated by tools/dev_corpus_mont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!(
            "// z[0..{}] := a * 2^(-{}) MOD {}",
            n - 1,
            64 * n,
            spec.name
        ),
        format!(
            "// with {} = 2^{} - 0x{},",
            spec.name,
            64 * n,
            big_hex_digits(&spec.c)
        ),
        format!(
            "// C = 0x{}, m = C^-1 MOD 2^64 = 0x{:x}.",
            big_hex_digits(&spec.c),
            spec.m
        ),
        "//".to_string(),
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

pub fn render_x86_query(
    spec: &Spec,
    symbol: &str,
    entry: usize,
    span: usize,
    end: usize,
) -> String {
    let n = spec.n;
    format!(
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = word (pc + 0x{entry:x}) /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (inverse_mod {name} (2 EXP {bits}) * a) MOD {name}))\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n                         R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name,
        bits = 64 * n
    )
}

fn spec_base_json(spec: &Spec) -> Vec<(&'static str, J)> {
    let p_low = big_to_low_u64(&spec.modulus);
    vec![
        ("n", J::int(spec.n as i64)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::BigInt(big_decimal(&spec.c))),
        ("C_hex", J::str(big_hex(&spec.c))),
        ("m_decimal", J::uint(spec.m)),
        ("m_hex", J::str(format!("0x{:x}", spec.m))),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("R_hex", J::str(big_hex(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        (
            "m_times_C_mod_2_64",
            J::uint(spec.m.wrapping_mul(big_to_low_u64(&spec.c)) & MASK64),
        ),
        (
            "p_times_m_mod_2_64",
            J::uint(p_low.wrapping_mul(spec.m) & MASK64),
        ),
    ]
}

pub fn emit_spec_x86(
    spec: &Spec,
    style: &str,
    symbol: &str,
    out_dir: &Path,
    query_prefix: &str,
) -> Result<J, String> {
    let n = spec.n;
    let mut ins = match style {
        "lg" => x86_build_legacy(n, spec.m, big_to_low_u64(&spec.c)),
        "adx" => x86_build_adx(n, spec.m, big_to_low_u64(&spec.c)),
        "sf" => x86_build_special(n, &spec.c),
        other => return Err(format!("unknown x86 style {other:?}")),
    };
    ins.insert(
        0,
        (
            "endbr64".to_string(),
            String::new(),
            "CET landing pad (trimmed from the code constant)".to_string(),
        ),
    );
    let source = render_x86_assembly(symbol, spec, &ins);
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
            "{symbol}: disassembly has {} instructions, source has {}",
            decoded.len(),
            ins.len()
        ));
    }
    if decoded.last().map(|s| s.mnemonic.as_str()) != Some("ret") {
        return Err(format!("{symbol}: final instruction is not ret"));
    }
    let layout = x86_layout(&decoded, "x86: no ret at the end of the routine")?;
    let query = render_x86_query(spec, symbol, layout.entry, layout.span, layout.end);
    let q_path = out_dir.join(format!("{query_prefix}_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let theorem = format!("{}_CORRECT", symbol.to_uppercase());
    let exec_name = format!(
        "{}_EXEC",
        symbol.to_uppercase().trim_end_matches("_CORRECT")
    );
    let mut fields = vec![
        ("n", J::int(n as i64)),
        ("style", J::str(style)),
        ("symbol", J::str(symbol)),
    ];
    fields.extend(spec_base_json(spec));
    fields.extend(vec![
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("{query_prefix}_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(theorem)),
        ("exec_name", J::str(exec_name)),
        ("code_entry", J::int(layout.entry as i64)),
        ("object", J::str(format!("{symbol}.o"))),
        (
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ),
        (
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(layout.executed as i64)),
        ("exit_offset", J::int(layout.end as i64)),
        ("code_span", J::int(layout.span as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
        ("disasm_instruction_count", J::int(decoded.len() as i64)),
        (
            "disasm_histogram",
            json_histogram(&histogram(decoded.iter().map(|s| s.mnemonic.clone()))),
        ),
    ]);
    if let Some(family) = &spec.family {
        fields.push(("family", J::str(family)));
    }
    Ok(J::obj(fields))
}

pub fn emit_spec(
    spec: &Spec,
    out_dir: &Path,
    assemble: bool,
    prefix: &str,
    query_prefix: &str,
) -> Result<J, String> {
    let n = spec.n;
    let ins = build_instructions(
        n,
        spec.m,
        spec.small_c
            .ok_or_else(|| "internal: small_C missing".to_string())?,
    );
    let executed = ins.len() - 1;
    let source = render_assembly(spec, &ins);
    let s_path = out_dir.join(format!("{prefix}_n{n}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_query(spec, executed);
    let q_path = out_dir.join(format!("{query_prefix}_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let theorem_suffix = spec.name.to_uppercase();
    let mut fields = vec![
        ("n", J::int(n as i64)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::BigInt(big_decimal(&spec.c))),
        ("C_hex", J::str(big_hex(&spec.c))),
        ("m_decimal", J::uint(spec.m)),
        ("m_hex", J::str(format!("0x{:x}", spec.m))),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("R_hex", J::str(big_hex(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        (
            "m_times_C_mod_2_64",
            J::uint(spec.m.wrapping_mul(big_to_low_u64(&spec.c)) & MASK64),
        ),
        (
            "p_times_m_mod_2_64",
            J::uint(big_to_low_u64(&spec.modulus).wrapping_mul(spec.m) & MASK64),
        ),
        ("source", J::str(format!("{prefix}_n{n}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("{query_prefix}_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("{theorem_suffix}_CORRECT"))),
        ("mc_name", J::str(format!("{prefix}_n{n}_mc"))),
        ("exec_name", J::str(format!("{theorem_suffix}_EXEC"))),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(executed as i64)),
        ("exit_offset", J::int((4 * executed) as i64)),
        ("code_span", J::int((4 * (executed + 1)) as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
    ];
    if let Some(variant) = &spec.variant {
        fields.push(("variant", J::str(variant)));
    }
    if assemble {
        let o_path = out_dir.join(format!("{prefix}_n{n}.o"));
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
        let dis = parse_arm_disassembly(&out.stdout_lossy());
        fields.push(("object", J::str(format!("{prefix}_n{n}.o"))));
        fields.push((
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ));
        fields.push((
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ));
        fields.push(("disasm_instruction_count", J::int(dis.len() as i64)));
        fields.push((
            "disasm_histogram",
            json_histogram(&histogram(dis.iter().map(|(m, _)| m.clone()))),
        ));
        if dis.len() != ins.len() {
            return Err(format!(
                "n={n}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
        if dis.last().map(|(m, _)| m.as_str()) != Some("ret") {
            return Err(format!(
                "n={n}: final instruction is {:?}, not ret",
                dis.last().map(|(m, _)| m.as_str()).unwrap_or("")
            ));
        }
    }
    Ok(J::obj(fields))
}

// ---------------------------------------------------------------------------
// montmul builder / renderer / emitter
// ---------------------------------------------------------------------------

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

pub fn render_montmul_assembly(spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised montmul (multiply-and-reduce) corpus.".to_string(),
        "// T11.102: generated by tools/dev_corpus_mont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!(
            "// z[0..{}] := a*b * 2^(-{}) MOD {}",
            n - 1,
            64 * n,
            spec.name
        ),
        format!(
            "// with {} = 2^{} - 0x{},",
            spec.name,
            64 * n,
            big_hex_digits(&spec.c)
        ),
        format!(
            "// C = 0x{} (odd), m = C^-1 MOD 2^64 = 0x{:x}.",
            big_hex_digits(&spec.c),
            spec.m
        ),
        "//".to_string(),
        "// ABI: x0 = z, x1 = a, x2 = b.  Full 2n-limb product, n in-place".to_string(),
        "// Montgomery rounds, one correction.  No stack is used.".to_string(),
        String::new(),
        ".text".to_string(),
        ".balign 4".to_string(),
        format!(".globl bignum_montmul_dev_n{n}"),
        format!(".type bignum_montmul_dev_n{n}, %function"),
        format!("bignum_montmul_dev_n{n}:"),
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
    lines.push(format!(
        ".size bignum_montmul_dev_n{n}, .-bignum_montmul_dev_n{n}"
    ));
    lines.push(String::new());
    lines.push(".section .note.GNU-stack,\"\",%progbits".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_montmul_query(spec: &Spec, executed: usize) -> String {
    let n = spec.n;
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let mut regs = vec!["X0".to_string()];
    for i in 2..30 {
        regs.push(format!("X{i}"));
    }
    let regs = regs.join("; ");
    format!(
        "`!z x y a b pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) bignum_montmul_dev_n{n}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x; y] s /\\\n                  bignum_from_memory (x,{n}) s = a /\\\n                  bignum_from_memory (y,{n}) s = b)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  (a * b <= 2 EXP {bits} * {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (inverse_mod {name} (2 EXP {bits}) * a * b) MOD {name}))\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name,
        bits = 64 * n
    )
}

pub fn emit_spec_montmul(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<J, String> {
    let n = spec.n;
    let ins = build_montmul_instructions(n, spec.m, big_to_low_u64(&spec.c));
    let executed = ins.len() - 1;
    let source = render_montmul_assembly(spec, &ins);
    let s_path = out_dir.join(format!("bignum_montmul_dev_n{n}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_montmul_query(spec, executed);
    let q_path = out_dir.join(format!("query_montmul_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let side_condition = format!("a * b <= 2 EXP {} * {}", 64 * n, spec.name);
    let mut fields = vec![
        ("n", J::int(n as i64)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::BigInt(big_decimal(&spec.c))),
        ("C_hex", J::str(big_hex(&spec.c))),
        ("m_decimal", J::uint(spec.m)),
        ("m_hex", J::str(format!("0x{:x}", spec.m))),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("R_hex", J::str(big_hex(&spec.r))),
        ("side_condition", J::str(&side_condition)),
        ("source", J::str(format!("bignum_montmul_dev_n{n}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_montmul_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        (
            "theorem",
            J::str(format!("BIGNUM_MONTMUL_DEV_N{n}_CORRECT")),
        ),
        ("mc_name", J::str(format!("bignum_montmul_dev_n{n}_mc"))),
        ("exec_name", J::str(format!("BIGNUM_MONTMUL_DEV_N{n}_EXEC"))),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(executed as i64)),
        ("exit_offset", J::int((4 * executed) as i64)),
        ("code_span", J::int((4 * (executed + 1)) as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
    ];
    if assemble {
        let o_path = out_dir.join(format!("bignum_montmul_dev_n{n}.o"));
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
        let dis = parse_arm_disassembly(&out.stdout_lossy());
        fields.push(("object", J::str(format!("bignum_montmul_dev_n{n}.o"))));
        fields.push((
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ));
        fields.push((
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ));
        fields.push(("disasm_instruction_count", J::int(dis.len() as i64)));
        fields.push((
            "disasm_histogram",
            json_histogram(&histogram(dis.iter().map(|(m, _)| m.clone()))),
        ));
        if dis.len() != ins.len() {
            return Err(format!(
                "montmul n={n}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
        if dis.last().map(|(m, _)| m.as_str()) != Some("ret") {
            return Err(format!(
                "montmul n={n}: final instruction is {:?}, not ret",
                dis.last().map(|(m, _)| m.as_str()).unwrap_or("")
            ));
        }
    }
    Ok(J::obj(fields))
}

// ---------------------------------------------------------------------------
// madd builder / renderer / emitter / selfcheck
// ---------------------------------------------------------------------------

pub fn build_madd_instructions(n: usize) -> Vec<Ins> {
    let t = |i: usize| format!("x{}", 16 + i);
    let top = format!("x{}", 16 + 2 * n);
    let mut ins = Vec::new();
    let mut emit = |m_: &str, o_: &str, n_: &str| {
        ins.push((m_.to_string(), o_.to_string(), n_.to_string()));
    };
    for i in 0..2 * n {
        emit("mov", &format!("{}, xzr", t(i)), "T = 0");
    }
    emit("mov", &format!("{top}, xzr"), "top = 0");
    for i in 0..n {
        emit(
            "ldr",
            &format!("x5, [x2, #0x{:x}]", 8 * i),
            &format!("b_{i}"),
        );
        emit("mov", "x8, xzr", "carry = 0");
        for j in 0..n {
            let k = i + j;
            emit(
                "ldr",
                &format!("x4, [x1, #0x{:x}]", 8 * j),
                &format!("a_{j}"),
            );
            emit("mul", "x6, x4, x5", &format!("lo of a_{j}*b_{i}"));
            emit("umulh", "x7, x4, x5", &format!("hi of a_{j}*b_{i}"));
            emit("adds", "x6, x6, x8", "lo += carry");
            emit("adcs", "x7, x7, xzr", "hi += CF");
            emit(
                "adds",
                &format!("x6, x6, {}", t(k)),
                &format!("lo += T_{k}"),
            );
            emit("adcs", "x7, x7, xzr", "hi += CF");
            emit("mov", &format!("{}, x6", t(k)), &format!("T_{k} = lo"));
            emit("mov", "x8, x7", "carry = hi");
        }
        emit("mov", &format!("{}, x8", t(i + n)), "store row carry");
    }
    emit("ldr", "x6, [x3, #0x0]", "c_0");
    emit("adds", &format!("{}, {}, x6", t(0), t(0)), "T_0 += c_0");
    for k in 1..n {
        emit(
            "ldr",
            &format!("x6, [x3, #0x{:x}]", 8 * k),
            &format!("c_{k}"),
        );
        emit(
            "adcs",
            &format!("{}, {}, x6", t(k), t(k)),
            &format!("T_{k} += c_{k}"),
        );
    }
    for k in n..2 * n {
        emit(
            "adcs",
            &format!("{}, {}, xzr", t(k), t(k)),
            "propagate carry",
        );
    }
    emit("adc", &format!("{top}, {top}, xzr"), "top += carry");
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
            &format!("{}, {}, {mem}", t(i), t(i + 1)),
            "result limbs",
        );
        i += 2;
    }
    if i < n {
        emit(
            "str",
            &format!("{}, [x0, #0x{:x}]", t(i), 8 * i),
            "result limb (odd width)",
        );
    }
    emit("ret", "", "");
    ins
}

pub fn render_madd_assembly(n: usize, ins: &[Ins]) -> String {
    let mut lines = vec![
        "// Private synthesised madd (a*b + c) corpus.".to_string(),
        "// XCII.602: generated by tools/dev_corpus_mont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := (a*b + c) MOD 2^{}", n - 1, 64 * n),
        "//".to_string(),
        "// ABI: x0 = z, x1 = a, x2 = b, x3 = c.  Full 2n-limb product plus an".to_string(),
        "// n-limb add with carry propagation.  No stack is used.".to_string(),
        String::new(),
        ".text".to_string(),
        ".balign 4".to_string(),
        format!(".globl bignum_madd_dev_n{n}"),
        format!(".type bignum_madd_dev_n{n}, %function"),
        format!("bignum_madd_dev_n{n}:"),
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
    lines.push(format!(
        ".size bignum_madd_dev_n{n}, .-bignum_madd_dev_n{n}"
    ));
    lines.push(String::new());
    lines.push(".section .note.GNU-stack,\"\",%progbits".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_madd_query(n: usize, executed: usize) -> String {
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let mut regs = vec!["X0".to_string()];
    for i in 2..30 {
        regs.push(format!("X{i}"));
    }
    let regs = regs.join("; ");
    format!(
        "`!z x y w a b c pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) bignum_madd_dev_n{n}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x; y; w] s /\\\n                  bignum_from_memory (x,{n}) s = a /\\\n                  bignum_from_memory (y,{n}) s = b /\\\n                  bignum_from_memory (w,{n}) s = c)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  bignum_from_memory (z,{n}) s = (a * b + c) MOD (2 EXP {bits}))\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        bits = 64 * n
    )
}

pub fn emit_spec_madd(n: usize, out_dir: &Path, assemble: bool) -> Result<J, String> {
    let ins = build_madd_instructions(n);
    let executed = ins.len() - 1;
    let source = render_madd_assembly(n, &ins);
    let s_path = out_dir.join(format!("bignum_madd_dev_n{n}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_madd_query(n, executed);
    let q_path = out_dir.join(format!("query_madd_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let mut fields = vec![
        ("n", J::int(n as i64)),
        ("scheme", J::str("a*b + c truncated to n limbs")),
        ("source", J::str(format!("bignum_madd_dev_n{n}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_madd_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("BIGNUM_MADD_DEV_N{n}_CORRECT"))),
        ("mc_name", J::str(format!("bignum_madd_dev_n{n}_mc"))),
        ("exec_name", J::str(format!("BIGNUM_MADD_DEV_N{n}_EXEC"))),
        ("instructions_total", J::int(ins.len() as i64)),
        ("executed", J::int(executed as i64)),
        ("exit_offset", J::int((4 * executed) as i64)),
        ("code_span", J::int((4 * (executed + 1)) as i64)),
        (
            "source_instruction_histogram",
            json_histogram(&histogram_ins(&ins)),
        ),
    ];
    if assemble {
        let o_path = out_dir.join(format!("bignum_madd_dev_n{n}.o"));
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
        let dis = parse_arm_disassembly(&out.stdout_lossy());
        fields.push(("object", J::str(format!("bignum_madd_dev_n{n}.o"))));
        fields.push((
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ));
        fields.push((
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ));
        fields.push(("disasm_instruction_count", J::int(dis.len() as i64)));
        fields.push((
            "disasm_histogram",
            json_histogram(&histogram(dis.iter().map(|(m, _)| m.clone()))),
        ));
        if dis.len() != ins.len() {
            return Err(format!(
                "madd n={n}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
        if dis.last().map(|(m, _)| m.as_str()) != Some("ret") {
            return Err(format!(
                "madd n={n}: final instruction is {:?}, not ret",
                dis.last().map(|(m, _)| m.as_str()).unwrap_or("")
            ));
        }
    }
    Ok(J::obj(fields))
}

// ---------------------------------------------------------------------------
// Numeric selfchecks
// ---------------------------------------------------------------------------

fn simulate_mont(
    instructions: &[(String, String)],
    n: usize,
    a: &ExactInt,
    b: Option<&ExactInt>,
    c: Option<&ExactInt>,
) -> Result<ExactInt, String> {
    let mut machine = ArmMachine::new();
    machine.set_reg(0, 0x10000);
    machine.set_reg(1, 0x20000);
    if b.is_some() {
        machine.set_reg(2, 0x30000);
    }
    if c.is_some() {
        machine.set_reg(3, 0x40000);
    }
    machine.load_input(0x20000, a, n);
    if let Some(b) = b {
        machine.load_input(0x30000, b, n);
    }
    if let Some(c) = c {
        machine.load_input(0x40000, c, n);
    }
    machine.execute(instructions)?;
    Ok(machine.output(0x10000, n))
}

pub fn selfcheck_madd(entries: &[(usize, String)], out_dir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(602);
    let mut failures = 0i64;
    for (n, object) in entries {
        let obj = out_dir.join(object);
        if !obj.exists() {
            eprintln!(
                "madd selfcheck: {} missing; run --assemble first",
                obj.display()
            );
            return 1;
        }
        let instructions = match crate::tools::dev_corpus_common::disassemble_arm(&obj) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let modulus = big_pow2((64 * n) as u64);
        let mut cases: Vec<(ExactInt, ExactInt, ExactInt)> = vec![
            (big_from_u64(0), big_from_u64(0), big_from_u64(0)),
            (big_from_u64(1), big_from_u64(1), big_from_u64(1)),
            (
                modulus.sub(&big_from_u64(1)),
                modulus.sub(&big_from_u64(1)),
                modulus.sub(&big_from_u64(1)),
            ),
            (
                big_from_u64(1),
                modulus.sub(&big_from_u64(1)),
                big_from_u64(0),
            ),
            (
                big_from_u64(0),
                modulus.sub(&big_from_u64(1)),
                modulus.sub(&big_from_u64(1)),
            ),
        ];
        while cases.len() < trials {
            cases.push((
                rng.rand_below(&modulus),
                rng.rand_below(&modulus),
                rng.rand_below(&modulus),
            ));
        }
        let mut ok = 0i64;
        for (a, b, c) in &cases {
            let got = match simulate_mont(&instructions, *n, a, Some(b), Some(c)) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let prod = a.mul(b).add(c);
            let want = big_mod(&prod, &modulus);
            if got == want {
                ok += 1;
            } else {
                failures += 1;
                println!(
                    "madd n={n} MISMATCH a={} b={} c={} got={} want={}",
                    big_hex(a),
                    big_hex(b),
                    big_hex(c),
                    big_hex(&got),
                    big_hex(&want)
                );
                break;
            }
        }
        println!(
            "madd n={n} instructions={} trials={} ok={ok}",
            instructions.len(),
            cases.len()
        );
    }
    if failures != 0 {
        1
    } else {
        0
    }
}

pub fn selfcheck_montmul(
    entries: &[(usize, String, ExactInt)],
    out_dir: &Path,
    trials: usize,
) -> i32 {
    let mut rng = Rng::new(589);
    let mut failures = 0i64;
    for (n, object, p) in entries {
        let obj = out_dir.join(object);
        if !obj.exists() {
            eprintln!(
                "montmul selfcheck: {} missing; run --assemble first",
                obj.display()
            );
            return 1;
        }
        let instructions = match crate::tools::dev_corpus_common::disassemble_arm(&obj) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let r = big_pow2((64 * n) as u64);
        let rinv = match big_mod_inv(&r, p) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let mut cases: Vec<(ExactInt, ExactInt)> = Vec::new();
        let boundary = vec![
            (big_from_u64(0), big_from_u64(0)),
            (big_from_u64(1), big_from_u64(1)),
            (big_from_u64(1), big_from_u64(2)),
            (big_from_u64(2), big_from_u64(1)),
            (big_from_u64(1), p.sub(&big_from_u64(1))),
            (p.sub(&big_from_u64(1)), big_from_u64(1)),
            (p.sub(&big_from_u64(1)), p.sub(&big_from_u64(1))),
            (r.sub(&big_from_u64(1)), big_from_u64(1)),
            (big_from_u64(1), r.sub(&big_from_u64(1))),
            (p.sub(&big_from_u64(1)), p.sub(&big_from_u64(2))),
        ];
        for (a, b) in boundary {
            if a.mul(&b) <= r.mul(p) {
                cases.push((a, b));
            }
        }
        while cases.len() < trials {
            let a = rng.rand_below(&r);
            let bmax = if a.is_zero() {
                r.sub(&big_from_u64(1))
            } else {
                let candidate = r.mul(p).floor_div(&a);
                if candidate > r.sub(&big_from_u64(1)) {
                    r.sub(&big_from_u64(1))
                } else {
                    candidate
                }
            };
            let b = rng.rand_below(&bmax.add(&big_from_u64(1)));
            cases.push((a, b));
        }
        let mut ok = 0i64;
        for (a, b) in &cases {
            let got = match simulate_mont(&instructions, *n, a, Some(b), None) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let want = big_mod_mul(&big_mod_mul(a, b, p), &rinv, p);
            if got == want {
                ok += 1;
            } else {
                failures += 1;
                println!(
                    "montmul n={n} MISMATCH a={} b={} got={} want={}",
                    big_hex(a),
                    big_hex(b),
                    big_hex(&got),
                    big_hex(&want)
                );
                break;
            }
        }
        println!(
            "montmul n={n} instructions={} trials={} ok={ok}",
            instructions.len(),
            cases.len()
        );
    }
    if failures != 0 {
        1
    } else {
        0
    }
}

pub fn selfcheck_demont(specs: &[Spec], out_dir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(581);
    let mut failures = 0i64;
    for spec in specs {
        let n = spec.n;
        let prefix = if spec.name.starts_with("p_dev_sf") {
            format!("bignum_demont_sf{}", spec.variant.as_deref().unwrap_or(""))
        } else {
            "bignum_demont_dev".to_string()
        };
        let obj = out_dir.join(format!("{prefix}_n{n}.o"));
        if !obj.exists() {
            eprintln!("selfcheck: {} missing; run --assemble first", obj.display());
            return 1;
        }
        let instructions = match crate::tools::dev_corpus_common::disassemble_arm(&obj) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let p = spec.modulus.clone();
        let rinv = match big_mod_inv(&spec.r, &p) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let mut ok = 0i64;
        for _ in 0..trials {
            let a = rng.rand_below(&p);
            let got = match simulate_mont(&instructions, n, &a, None, None) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let want = big_mod_mul(&rinv, &a, &p);
            if got == want {
                ok += 1;
            } else {
                failures += 1;
                println!(
                    "n={n} MISMATCH a={} got={} want={}",
                    big_hex(&a),
                    big_hex(&got),
                    big_hex(&want)
                );
                break;
            }
        }
        println!(
            "n={n} instructions={} trials={trials} ok={ok}",
            instructions.len()
        );
    }
    if failures != 0 {
        1
    } else {
        0
    }
}

fn x86_write_vectors(
    path: &Path,
    n: usize,
    p: &ExactInt,
    trials: usize,
    rng: &mut Rng,
) -> Result<(usize, usize), String> {
    let r = big_pow2((64 * n) as u64);
    let r_inv = big_mod_inv(&r, p)?;
    let two64 = big_pow2(64);
    let mut specials: Vec<ExactInt> = Vec::new();
    for a in [
        big_from_u64(0),
        big_from_u64(1),
        p.sub(&big_from_u64(1)),
        p.sub(&big_from_u64(2)),
        p.sub(&big_from_u64(1)).floor_div(&big_from_u64(2)),
        big_pow2((64 * n - 1) as u64),
        two64.sub(&big_from_u64(1)),
        two64.sub(&big_from_u64(2)),
    ] {
        if !a.is_negative() && a < *p {
            specials.push(a);
        }
    }
    let mut cases: Vec<ExactInt> = specials.clone();
    for _ in 0..trials {
        cases.push(rng.rand_below(p));
    }
    let mut blob: Vec<u8> = Vec::new();
    blob.extend_from_slice(&(n as u64).to_le_bytes());
    blob.extend_from_slice(&(cases.len() as u64).to_le_bytes());
    for a in &cases {
        for limb in big_limbs_u64(a, n) {
            blob.extend_from_slice(&limb.to_le_bytes());
        }
        let exp = big_mod_mul(a, &r_inv, p);
        for limb in big_limbs_u64(&exp, n) {
            blob.extend_from_slice(&limb.to_le_bytes());
        }
    }
    fs::write(path, &blob).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok((specials.len(), cases.len()))
}

struct X86EntryInfo {
    n: usize,
    style: String,
    symbol: String,
    modulus: ExactInt,
    object: String,
}

pub fn selfcheck_x86(
    entries: &[X86EntryInfo],
    out_dir: &Path,
    workdir: &Path,
    trials: usize,
) -> i32 {
    let mut rng = Rng::new(587);
    if let Err(e) = fs::create_dir_all(workdir) {
        eprintln!("{e}");
        return 1;
    }
    let mut stats: Vec<(usize, usize, usize)> = Vec::new();
    for entry in entries {
        let vec_path = workdir.join(format!("{}.vec", entry.symbol));
        match x86_write_vectors(&vec_path, entry.n, &entry.modulus, trials, &mut rng) {
            Ok((specials, cases)) => stats.push((trials, specials, cases)),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let mut lines: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "#include <stdlib.h>".to_string(),
        "#include <string.h>".to_string(),
        "typedef void (*fn_t)(uint64_t *, const uint64_t *);".to_string(),
    ];
    for entry in entries {
        lines.push(format!(
            "extern void {}(uint64_t *, const uint64_t *);",
            entry.symbol
        ));
    }
    lines.push("struct ent { const char *name; int n; fn_t fn; };".to_string());
    lines.push("static struct ent tab[] = {".to_string());
    for entry in entries {
        lines.push(format!(
            "  {{\"{}\", {}, {}}},",
            entry.symbol, entry.n, entry.symbol
        ));
    }
    lines.push("};".to_string());
    lines.push(
        "int main(int argc, char **argv) {\n  const uint64_t GUARD = 0xDEADBEEFCAFEBABEULL;\n  if (argc < 2) { fprintf(stderr, \"usage: %s <vecdir>\\n\", argv[0]); return 2; }\n  int rc = 0;\n  for (size_t t = 0; t < sizeof(tab)/sizeof(tab[0]); t++) {\n    char path[4096];\n    snprintf(path, sizeof path, \"%s/%s.vec\", argv[1], tab[t].name);\n    FILE *f = fopen(path, \"rb\");\n    if (!f) { perror(path); return 2; }\n    uint64_t hdr[2];\n    if (fread(hdr, 8, 2, f) != 2) { fprintf(stderr, \"short header %s\\n\", path); return 2; }\n    uint64_t n = hdr[0], count = hdr[1];\n    if (n != (uint64_t)tab[t].n) { fprintf(stderr, \"width mismatch %s\\n\", path); return 2; }\n    uint64_t *a = malloc(n*8), *exp = malloc(n*8), *ain = malloc(n*8), *z = malloc((n+2)*8);\n    uint64_t fail = 0;\n    for (uint64_t c = 0; c < count; c++) {\n      if (fread(a, 8, n, f) != n || fread(exp, 8, n, f) != n) { fprintf(stderr, \"short case %s\\n\", path); return 2; }\n      memcpy(ain, a, n*8);\n      for (uint64_t i = 0; i < n+2; i++) z[i] = GUARD;\n      tab[t].fn(z, a);\n      int good = 1;\n      for (uint64_t i = 0; i < n; i++) if (z[i] != exp[i]) good = 0;\n      for (uint64_t i = 0; i < n; i++) if (a[i] != ain[i]) good = 0;\n      if (z[n] != GUARD || z[n+1] != GUARD) good = 0;\n      if (!good) { if (!fail) fprintf(stderr, \"FAIL %s case=%llu\\n\", tab[t].name, (unsigned long long)c); fail++; }\n    }\n    printf(\"%s n=%d cases=%llu ok=%llu\\n\", tab[t].name, tab[t].n, (unsigned long long)count, (unsigned long long)(count-fail));\n    if (fail) rc = 1;\n    free(a); free(exp); free(ain); free(z); fclose(f);\n  }\n  return rc;\n}"
            .to_string(),
    );
    let objects: Vec<String> = entries
        .iter()
        .map(|e| out_dir.join(&e.object).to_string_lossy().into_owned())
        .collect();
    let output = match crate::tools::dev_corpus_common::build_and_run_c(
        workdir,
        "harness.c",
        &(lines.join("\n") + "\n"),
        None,
        &objects,
        "harness",
        &[workdir.to_string_lossy().into_owned()],
    ) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    print!("{}", output.stdout_lossy());
    eprint!("{}", output.stderr_lossy());
    let stdout = output.stdout_lossy();
    for line in stdout.lines() {
        for (entry, (tr, sp, total)) in entries.iter().zip(stats.iter()) {
            if line.starts_with(&format!("{} ", entry.symbol)) {
                println!(
                    "  x86 {} n={} random={} specials={} total={} -> {}",
                    entry.style, entry.n, tr, sp, total, line
                );
            }
        }
    }
    output.exit_code.unwrap_or(1)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

type MainArgs = (bool, bool, bool, bool, bool, usize, PathBuf, PathBuf);

fn parse_args(argv: &[String]) -> Result<(bool, MainArgs), (i32, String)> {
    let mut assemble = false;
    let mut selfcheck = false;
    let mut selfcheck_montmul = false;
    let mut selfcheck_madd = false;
    let mut x86_selfcheck = false;
    let mut trials: usize = 5000;
    let root = repo_root();
    let mut out = root.join("research/dev-corpus/mont");
    let mut x86_workdir = root.join(".bench/xcii587");
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--assemble" => {
                assemble = true;
                i += 1;
            }
            "--selfcheck" => {
                selfcheck = true;
                i += 1;
            }
            "--selfcheck-montmul" => {
                selfcheck_montmul = true;
                i += 1;
            }
            "--selfcheck-madd" => {
                selfcheck_madd = true;
                i += 1;
            }
            "--x86-selfcheck" => {
                x86_selfcheck = true;
                i += 1;
            }
            "-h" | "--help" => {
                return Ok((
                    true,
                    (false, false, false, false, false, 0, out, x86_workdir),
                ))
            }
            "--trials" | "--out" | "--x86-workdir" => {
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
            }
            other => {
                if let Some(value) = other.strip_prefix("--trials=") {
                    trials = value.parse::<i64>().map_err(|_| {
                        (
                            2,
                            format!("argument --trials: invalid int value: '{value}'"),
                        )
                    })? as usize;
                    i += 1;
                } else if let Some(value) = other.strip_prefix("--out=") {
                    out = PathBuf::from(value);
                    i += 1;
                } else if let Some(value) = other.strip_prefix("--x86-workdir=") {
                    x86_workdir = PathBuf::from(value);
                    i += 1;
                } else {
                    return Err((2, format!("unrecognized arguments: {other}")));
                }
            }
        }
    }
    Ok((
        false,
        (
            assemble,
            selfcheck,
            selfcheck_montmul,
            selfcheck_madd,
            x86_selfcheck,
            trials,
            out,
            x86_workdir,
        ),
    ))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let (assemble, run_selfcheck, run_montmul, run_madd, run_x86, trials, out_dir, x86_workdir) =
        match parse_args(argv) {
            Ok((true, _)) => {
                println!("usage: dev_corpus_mont [--assemble] [--selfcheck] [--selfcheck-montmul] [--selfcheck-madd] [--x86-selfcheck] [--trials N] [--out DIR] [--x86-workdir DIR]");
                return 0;
            }
            Ok((false, values)) => values,
            Err((code, message)) => {
                eprintln!("dev_corpus_mont: error: {message}");
                return code;
            }
        };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_mont: {e}");
        return 1;
    }
    let base_specs: Vec<Spec> = match SPECIAL_WIDTHS_BASE.iter().map(|n| base_spec(*n)).collect() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut special_specs: Vec<Spec> = Vec::new();
    for tag in ["s32", "s15"] {
        for n in SPECIAL_WIDTHS {
            match special_modulus_constants(n, tag) {
                Ok(s) => special_specs.push(s),
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            }
        }
    }
    let mut widths_json: Vec<J> = Vec::new();
    for spec in &base_specs {
        match emit_spec(spec, &out_dir, assemble, "bignum_demont_dev", "query_dev") {
            Ok(j) => widths_json.push(j),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let mut special_json: Vec<J> = Vec::new();
    for spec in &special_specs {
        let tag = spec.variant.as_deref().unwrap_or("");
        match emit_spec(
            spec,
            &out_dir,
            assemble,
            &format!("bignum_demont_sf{tag}"),
            &format!("query_sf{tag}"),
        ) {
            Ok(j) => special_json.push(j),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let x86_special_specs: Vec<Spec> = match X86_WIDTHS
        .iter()
        .map(|n| x86_special_constants(*n))
        .collect()
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut x86_json: Vec<J> = Vec::new();
    let mut x86_entries: Vec<X86EntryInfo> = Vec::new();
    for n in X86_WIDTHS {
        let general = base_spec(n).expect("base spec");
        for style in ["lg", "adx"] {
            let symbol = format!("bignum_demont_x86_{style}_n{n}");
            match emit_spec_x86(
                &general,
                style,
                &symbol,
                &out_dir,
                &format!("query_x86_{style}"),
            ) {
                Ok(j) => {
                    x86_json.push(j);
                    x86_entries.push(X86EntryInfo {
                        n,
                        style: style.to_string(),
                        symbol,
                        modulus: general.modulus.clone(),
                        object: format!("bignum_demont_x86_{style}_n{n}.o"),
                    });
                }
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            }
        }
        let sf = x86_special_specs
            .iter()
            .find(|s| s.n == n)
            .expect("x86 special");
        let symbol = format!("bignum_demont_x86_sf_n{n}");
        match emit_spec_x86(sf, "sf", &symbol, &out_dir, "query_x86_sf") {
            Ok(j) => {
                x86_json.push(j);
                x86_entries.push(X86EntryInfo {
                    n,
                    style: "sf".to_string(),
                    symbol,
                    modulus: sf.modulus.clone(),
                    object: format!("bignum_demont_x86_sf_n{n}.o"),
                });
            }
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let mut montmul_json: Vec<J> = Vec::new();
    let mut montmul_entries: Vec<(usize, String, ExactInt)> = Vec::new();
    for n in MONTMUL_WIDTHS {
        let spec = base_spec(n).expect("base spec");
        match emit_spec_montmul(&spec, &out_dir, true) {
            Ok(j) => {
                montmul_json.push(j);
                montmul_entries.push((
                    n,
                    format!("bignum_montmul_dev_n{n}.o"),
                    spec.modulus.clone(),
                ));
            }
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let mut madd_json: Vec<J> = Vec::new();
    let mut madd_entries: Vec<(usize, String)> = Vec::new();
    for n in MADD_WIDTHS {
        match emit_spec_madd(n, &out_dir, true) {
            Ok(j) => {
                madd_json.push(j);
                madd_entries.push((n, format!("bignum_madd_dev_n{n}.o")));
            }
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let mut all_moduli = base_specs.clone();
    all_moduli.extend(special_specs.clone());
    all_moduli.extend(x86_special_specs.clone());
    if let Err(e) = fs::write(
        out_dir.join("dev_moduli.ml"),
        render_dev_moduli(&all_moduli),
    ) {
        eprintln!("{e}");
        return 1;
    }
    let manifest = J::obj(vec![
        (
            "task",
            J::str("T11.99.6 (first half) + T11.100.1 special-form extension + T11.102 montmul"),
        ),
        (
            "scheme",
            J::str("p256k1-style multiplier fold, one mul/umulh pair per limb"),
        ),
        (
            "modulus_family",
            J::str("p_n = 2^(64n) - C_n, C_n = 0x100000000 + (2n+1) (odd)"),
        ),
        (
            "special_form_family",
            J::str("p_sf = 2^(64n) - C_sf, C_sf in {2^32+1, 2^32+2^24+1} (p384-shape sparse shift minus one; p_sf == 2^32-1 mod 2^64)"),
        ),
        (
            "montgomery_multiplier",
            J::str("m_n = C_n^(-1) mod 2^64 = -p_n^(-1) mod 2^64"),
        ),
        (
            "factor",
            J::str("R_n = 2^(64n); gcd(R_n, p_n) = 1 because p_n is odd"),
        ),
        ("widths", J::arr(widths_json.clone())),
        ("special_form", J::arr(special_json.clone())),
        (
            "x86",
            J::obj(vec![
                (
                    "abi",
                    J::str("System V AMD64: rdi = z, rsi = a (void f(uint64_t*, const uint64_t*))"),
                ),
                (
                    "styles",
                    J::obj(vec![
                        ("lg", J::str("legacy telescoping multiplier fold: imul/mul/sub/sbb/neg")),
                        ("adx", J::str("same fold with mulx and an adcx borrow chain (single carry)")),
                        ("sf", J::str("p384-shaped special-form bulk fold: mov/shl/add quotient triple, mulx/adc/sub/sbb")),
                    ]),
                ),
                (
                    "x86_general_family",
                    J::str("p_n = 2^(64n) - (0x100000000 + 2n + 1) (reuses p_dev_n{n})"),
                ),
                (
                    "x86_special_family",
                    J::str("p = 2^(64n) - (2^128 + 2^96 - 2^32 + 1), m = 2^32 + 1"),
                ),
                ("routines", J::arr(x86_json.clone())),
            ]),
        ),
        (
            "montmul",
            J::obj(vec![
                ("abi", J::str("x0 = z, x1 = a, x2 = b")),
                (
                    "scheme",
                    J::str("full 2n-limb schoolbook product, then n in-place Montgomery rounds (subtract q_i*C at word i, add q_i at word n+i), then one correction"),
                ),
                (
                    "invariant",
                    J::str("B^n * t = a*b + p*q (B = 2^64, t pre-correction, q quotient)"),
                ),
                ("side_condition", J::str("a * b <= 2^(64n) * p")),
                ("widths", J::arr(montmul_json.clone())),
            ]),
        ),
        (
            "madd",
            J::obj(vec![
                ("abi", J::str("x0 = z, x1 = a, x2 = b, x3 = c")),
                (
                    "scheme",
                    J::str("schoolbook 2n-limb product, then an n-limb add of c with carry propagation; z is the low n limbs"),
                ),
                (
                    "specification",
                    J::str("bignum_from_memory (z,n) = (a*b + c) MOD 2^(64n)"),
                ),
                ("widths", J::arr(madd_json.clone())),
            ]),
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
    println!("n  modulus              C            m                  instr  exec  exit  span");
    for j in widths_json.iter().chain(special_json.iter()) {
        let n = j
            .get("n")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let name = j
            .get("modulus_name")
            .and_then(|v| match v {
                J::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        let c_hex = j
            .get("C_hex")
            .and_then(|v| match v {
                J::Str(s) => Some(s.trim_start_matches("0x")),
                _ => None,
            })
            .unwrap_or("");
        let m = j
            .get("m_decimal")
            .and_then(|v| match v {
                J::Int(i) => Some(*i as u64),
                J::UInt(u) => Some(*u),
                _ => None,
            })
            .unwrap_or(0);
        let instr = j
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exec = j
            .get("executed")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exit = j
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let span = j
            .get("code_span")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        println!(
            "{n}  {:<20} 0x{:<10} 0x{:016x}  {:5}  {:4}  0x{:02x}  0x{:02x}",
            name, c_hex, m, instr, exec, exit, span
        );
    }
    println!("wrote {}", manifest_path.display());
    println!("x86  style  modulus              C                  m                   instr  exec  exit  span");
    for j in &x86_json {
        let n = j
            .get("n")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let style = j
            .get("style")
            .and_then(|v| match v {
                J::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        let name = j
            .get("modulus_name")
            .and_then(|v| match v {
                J::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        let c_hex = j
            .get("C_hex")
            .and_then(|v| match v {
                J::Str(s) => Some(s.trim_start_matches("0x")),
                _ => None,
            })
            .unwrap_or("");
        let m = j
            .get("m_decimal")
            .and_then(|v| match v {
                J::Int(i) => Some(*i as u64),
                J::UInt(u) => Some(*u),
                _ => None,
            })
            .unwrap_or(0);
        let instr = j
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exec = j
            .get("executed")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exit = j
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let span = j
            .get("code_span")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        println!(
            "{n}    {:<4}   {:<20} 0x{:<16} 0x{:016x}  {:5}  {:4}  0x{:03x} 0x{:03x}",
            style, name, c_hex, m, instr, exec, exit, span
        );
    }
    println!("n  montmul modulus       C            m                  instr  exec  exit  span");
    for j in &montmul_json {
        let n = j
            .get("n")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let name = j
            .get("modulus_name")
            .and_then(|v| match v {
                J::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        let c_hex = j
            .get("C_hex")
            .and_then(|v| match v {
                J::Str(s) => Some(s.trim_start_matches("0x")),
                _ => None,
            })
            .unwrap_or("");
        let m = j
            .get("m_decimal")
            .and_then(|v| match v {
                J::Int(i) => Some(*i as u64),
                J::UInt(u) => Some(*u),
                _ => None,
            })
            .unwrap_or(0);
        let instr = j
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exec = j
            .get("executed")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exit = j
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let span = j
            .get("code_span")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        println!(
            "{n}  {:<20} 0x{:<10} 0x{:016x}  {:5}  {:4}  0x{:02x}  0x{:02x}",
            name, c_hex, m, instr, exec, exit, span
        );
    }
    println!("n  madd    instr  exec  exit  span");
    for j in &madd_json {
        let n = j
            .get("n")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let instr = j
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exec = j
            .get("executed")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exit = j
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let span = j
            .get("code_span")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        println!(
            "{n}         {:5}  {:4}  0x{:02x}  0x{:02x}",
            instr, exec, exit, span
        );
    }
    if run_selfcheck {
        return selfcheck_demont(
            &all_moduli[..base_specs.len() + special_specs.len()],
            &out_dir,
            trials,
        );
    }
    if run_montmul {
        return selfcheck_montmul(&montmul_entries, &out_dir, trials);
    }
    if run_madd {
        return selfcheck_madd(&madd_entries, &out_dir, trials);
    }
    if run_x86 {
        return selfcheck_x86(&x86_entries, &out_dir, &x86_workdir, trials);
    }
    0
}
