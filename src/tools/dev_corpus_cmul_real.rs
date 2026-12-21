//! Native port of `tools/dev_corpus_cmul_real.py` (T11.131.6d).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::exact_int::ExactInt;
use crate::tools::dev_corpus_common::{
    big_decimal, big_from_u64, big_hex, big_limbs_u64, big_mod, big_mod_mul, big_pow2, emit,
    histogram, histogram_ins, json_histogram, parse_x86_disassembly, x86_layout, Ins, MASK64,
};
use crate::tools::py_json::J;
use crate::tools::sha256;

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn c384() -> ExactInt {
    big_pow2(128)
        .add(&big_pow2(96))
        .sub(&big_pow2(32))
        .add(&big_from_u64(1))
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub class: String,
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
            n: 6,
            name: "p_cmul_real_p384".to_string(),
            residue: big_mod(&r384, &p384),
            modulus: p384.clone(),
            r: r384,
            family: "cmul_real_p384_like".to_string(),
            c: Some(c.clone()),
            c_limbs: Some(big_limbs_u64(&c, 3)),
            p_limbs: big_limbs_u64(&p384, 6),
            symbol: "bignum_cmul_real_x86_p384".to_string(),
            theorem: "P_CMUL_REAL_X86_P384_CORRECT".to_string(),
            exec_name: "P_CMUL_REAL_X86_P384_EXEC".to_string(),
        },
        Spec {
            class: "p521_like_shift".to_string(),
            n: 9,
            name: "p_cmul_real_p521".to_string(),
            residue: big_mod(&r576, &p521),
            modulus: p521.clone(),
            r: r576,
            family: "cmul_real_p521_like".to_string(),
            c: None,
            c_limbs: None,
            p_limbs: big_limbs_u64(&p521, 9),
            symbol: "bignum_cmul_real_x86_p521".to_string(),
            theorem: "P_CMUL_REAL_X86_P521_CORRECT".to_string(),
            exec_name: "P_CMUL_REAL_X86_P521_EXEC".to_string(),
        },
    ]
}

fn mem(base: &str, off: usize) -> String {
    if off == 0 {
        format!("[{base}]")
    } else {
        format!("[{base}+{off}]")
    }
}

fn mov_imm(ins: &mut Vec<Ins>, reg: &str, value: u64, note: &str) {
    emit(ins, "mov", &format!("{reg}, 0x{value:x}"), note);
}

pub fn x86_p384_instructions(spec: &Spec) -> Result<Vec<Ins>, String> {
    if spec.n != 6 || spec.c_limbs.is_none() {
        return Err("x86 p384 generator requires n=6 with C limbs".to_string());
    }
    let c_limbs = spec.c_limbs.as_ref().unwrap();
    let p_limbs = &spec.p_limbs;
    if c_limbs.len() > 4 {
        return Err("x86 p384 generator supports at most four C limbs".to_string());
    }
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    let a = ["r8", "r9", "r10", "r11", "r12", "r13"];
    for i in 0..6 {
        emit(&mut ins, 
            "mov",
            &format!("{}, {}", a[i], mem("rdx", 8 * i)),
            &format!("load input limb {i}"),
        );
    }
    emit(&mut ins, "mov", "rbp, 0", "product carry = 0");
    for i in 0..6 {
        emit(&mut ins, "mov", &format!("rax, {}", a[i]), &format!("a_{i}"));
        emit(&mut ins, "mul", "rsi", &format!("rdx:rax = a_{i} * c"));
        emit(&mut ins, "add", "rax, rbp", &format!("add carry to low limb {i}"));
        emit(&mut ins, "adc", "rdx, 0", &format!("add carry-out to high limb {i}"));
        emit(&mut ins, "mov", "rbp, rdx", &format!("next carry after limb {i}"));
        emit(&mut ins, 
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store T{i}"),
        );
    }
    let p_regs = ["r8", "r9", "r10", "r11", "r12"];
    let l = c_limbs.len();
    if l + 1 > p_regs.len() {
        return Err("x86 p384 generator: P register pool too small".to_string());
    }
    emit(&mut ins, "mov", "rax, rbp", "T6");
    mov_imm(&mut ins, "r12", c_limbs[0], "C limb 0");
    emit(&mut ins, "mul", "r12", "rdx:rax = T6 * C0");
    emit(&mut ins, "mov", &format!("{}, rax", p_regs[0]), "P0 = lo(T6*C0)");
    emit(&mut ins, "mov", "r13, rdx", "pending high of column 0");
    for j in 1..l {
        emit(&mut ins, "mov", "rax, rbp", &format!("T6 for C limb {j}"));
        mov_imm(&mut ins, "r12", c_limbs[j], &format!("C limb {j}"));
        emit(&mut ins, "mul", "r12", &format!("rdx:rax = T6 * C{j}"));
        emit(&mut ins, "add", "rax, r13", &format!("P{j} = lo + pending high"));
        emit(&mut ins, 
            "mov",
            &format!("{}, rax", p_regs[j]),
            &format!("store P{j}"),
        );
        emit(&mut ins, 
            "adc",
            "rdx, 0",
            &format!("add carry into high word after P{j}"),
        );
        emit(&mut ins, "mov", "r13, rdx", &format!("pending high after column {j}"));
    }
    emit(&mut ins, 
        "mov",
        &format!("{}, r13", p_regs[l]),
        &format!("P{l} = top limb of T6*C"),
    );
    emit(&mut ins, "mov", "rax, [rdi]", "T0");
    emit(&mut ins, "add", "rax, r8", "X0 = T0 + P0");
    emit(&mut ins, "mov", "[rdi], rax", "store X0");
    emit(&mut ins, "mov", "rcx, 0", "clear X carry");
    emit(&mut ins, "adc", "rcx, 0", "X carry after limb 0");
    for k in 1..6 {
        emit(&mut ins, 
            "mov",
            &format!("rax, {}", mem("rdi", 8 * k)),
            &format!("T{k}"),
        );
        if k <= l {
            emit(&mut ins, 
                "add",
                &format!("rax, {}", p_regs[k]),
                &format!("T{k} + P{k}"),
            );
            emit(&mut ins, "mov", "rdx, 0", &format!("clear carry capture {k}"));
            emit(&mut ins, "adc", "rdx, 0", &format!("carry of T{k}+P{k}"));
            emit(&mut ins, "add", "rax, rcx", &format!("+ X carry into limb {k}"));
            emit(&mut ins, "adc", "rdx, 0", &format!("accumulate X carry {k}"));
            emit(&mut ins, "mov", "rcx, rdx", &format!("update X carry after limb {k}"));
        } else {
            emit(&mut ins, "add", "rax, rcx", &format!("T{k} + X carry"));
            emit(&mut ins, "mov", "rdx, 0", &format!("clear carry capture {k}"));
            emit(&mut ins, "adc", "rdx, 0", &format!("capture X carry {k}"));
            emit(&mut ins, "mov", "rcx, rdx", &format!("update X carry after limb {k}"));
        }
        emit(&mut ins, 
            "mov",
            &format!("{}, rax", mem("rdi", 8 * k)),
            &format!("store X{k}"),
        );
    }
    emit(&mut ins, "mov", "rbp, rcx", "save X overflow at bit 384");
    let d = ["r8", "r9", "r10", "r11", "r12", "r13"];
    for i in 0..6 {
        emit(&mut ins, 
            "mov",
            &format!("{}, {}", d[i], mem("rdi", 8 * i)),
            &format!("load X{i}"),
        );
        mov_imm(&mut ins, "r14", p_limbs[i], &format!("p limb {i}"));
        if i == 0 {
            emit(&mut ins, "sub", &format!("{}, r14", d[i]), "X0 - p0");
        } else {
            emit(&mut ins, 
                "sbb",
                &format!("{}, r14", d[i]),
                &format!("X{i} - p{i} - borrow"),
            );
        }
    }
    emit(&mut ins, "mov", "r15, 0", "clear borrow capture");
    emit(&mut ins, "adc", "r15, 0", "borrow = 1 iff X < p");
    let mut c_ext: Vec<u64> = c_limbs.clone();
    c_ext.resize(6, 0);
    emit(&mut ins, "mov", "rbx, 0", "X+C carry initialise");
    for i in 0..6 {
        emit(&mut ins, 
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("load X{i}"),
        );
        mov_imm(&mut ins, "rcx", c_ext[i], &format!("C limb {i}"));
        emit(&mut ins, "mov", "rdx, rax", &format!("Z{i} = X{i}"));
        emit(&mut ins, "add", "rdx, rcx", &format!("Z{i} + C{i}"));
        emit(&mut ins, "mov", "r14, 0", &format!("clear Z{i} carry"));
        emit(&mut ins, "adc", "r14, 0", &format!("capture Z{i} carry"));
        emit(&mut ins, "add", "rdx, rbx", &format!("+ X+C carry into limb {i}"));
        emit(&mut ins, "adc", "r14, 0", &format!("accumulate Z{i} carry"));
        emit(&mut ins, 
            "mov",
            "rbx, r14",
            &format!("update X+C carry after limb {i}"),
        );
        emit(&mut ins, "mov", &format!("r14, {}", d[i]), &format!("val = D{i}"));
        emit(&mut ins, "test", "r15, r15", "borrow?");
        emit(&mut ins, "cmovne", "r14, rax", &format!("if X<p keep X{i}"));
        emit(&mut ins, "test", "rbp, rbp", "overflow?");
        emit(&mut ins, "cmovne", "r14, rdx", &format!("if overflow use Z{i}"));
        emit(&mut ins, 
            "mov",
            &format!("{}, r14", mem("rdi", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

pub fn x86_p521_instructions(spec: &Spec) -> Result<Vec<Ins>, String> {
    if spec.n != 9 {
        return Err("x86 p521 generator requires n=9".to_string());
    }
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    let p_limbs = &spec.p_limbs;
    let c55: u64 = 1 << 55;
    let a = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rcx"];
    for i in 0..9 {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", a[i], mem("rdx", 8 * i)),
            &format!("load input limb {i}"),
        );
    }
    emit(&mut ins, "mov", "rbp, 0", "product carry = 0");
    for i in 0..9 {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", a[i]),
            &format!("a_{i}"),
        );
        emit(&mut ins, "mul", "rsi", &format!("rdx:rax = a_{i} * c"));
        emit(
            &mut ins,
            "add",
            "rax, rbp",
            &format!("add carry to low limb {i}"),
        );
        emit(
            &mut ins,
            "adc",
            "rdx, 0",
            &format!("add carry-out to high limb {i}"),
        );
        emit(
            &mut ins,
            "mov",
            "rbp, rdx",
            &format!("next carry after limb {i}"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store T{i}"),
        );
    }
    emit(&mut ins, "mov", &format!("r8, 0x{c55:x}"), "2^55 constant");
    emit(&mut ins, "mov", "rax, [rdi+64]", "T8");
    emit(&mut ins, "mul", "r8", "rdx:rax = T8 * 2^55");
    emit(&mut ins, "mov", "r10, rdx", "hi_part = T8 >> 9");
    emit(&mut ins, "mov", "r9, 0x200", "512 constant");
    emit(&mut ins, "mov", "rax, r10", "hi_part");
    emit(&mut ins, "mul", "r9", "rdx:rax = hi_part * 512");
    emit(&mut ins, "mov", "rcx, [rdi+64]", "reload T8");
    emit(&mut ins, "sub", "rcx, rax", "L8 = T8 - 512*hi_part");
    emit(&mut ins, "mov", "[rdi+64], rcx", "store L8");
    emit(&mut ins, "mov", "rax, rbp", "T9");
    emit(&mut ins, "mul", "r8", "rdx:rax = T9 * 2^55");
    emit(&mut ins, "mov", "r8, rax", "H0 = lo(T9*2^55)");
    emit(&mut ins, "mov", "r9, rdx", "H1 = hi(T9*2^55)");
    emit(&mut ins, "add", "r8, r10", "H0 += hi_part");
    emit(&mut ins, "adc", "r9, 0", "H1 += carry");
    emit(&mut ins, "mov", "rax, [rdi]", "L0");
    emit(&mut ins, "add", "rax, r8", "S0 = L0 + H0");
    emit(&mut ins, "mov", "[rdi], rax", "store S0");
    emit(&mut ins, "mov", "rcx, 0", "clear S carry");
    emit(&mut ins, "adc", "rcx, 0", "S carry after limb 0");
    emit(&mut ins, "mov", "rax, [rdi+8]", "L1");
    emit(&mut ins, "mov", "rdx, 0", "clear capture");
    emit(&mut ins, "add", "rax, r9", "L1 + H1");
    emit(&mut ins, "adc", "rdx, 0", "capture limb1 carry");
    emit(&mut ins, "add", "rax, rcx", "+ S carry into limb 1");
    emit(&mut ins, "adc", "rdx, 0", "accumulate S limb1 carry");
    emit(&mut ins, "mov", "rcx, rdx", "update S carry after limb 1");
    emit(&mut ins, "mov", "[rdi+8], rax", "store S1");
    for i in 2..9 {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("L{i}"),
        );
        emit(&mut ins, "add", "rax, rcx", &format!("L{i} + S carry"));
        emit(&mut ins, "mov", "rdx, 0", &format!("clear S{i} capture"));
        emit(&mut ins, "adc", "rdx, 0", &format!("capture S{i} carry"));
        emit(
            &mut ins,
            "mov",
            "rcx, rdx",
            &format!("update S carry after limb {i}"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store S{i}"),
        );
    }
    let d = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rcx"];
    for i in 0..9 {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", d[i], mem("rdi", 8 * i)),
            &format!("load S{i}"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("rax, 0x{:x}", p_limbs[i]),
            &format!("p limb {i}"),
        );
        if i == 0 {
            emit(&mut ins, "sub", &format!("{}, rax", d[i]), "S0 - p0");
        } else {
            emit(
                &mut ins,
                "sbb",
                &format!("{}, rax", d[i]),
                &format!("S{i} - p{i} - borrow"),
            );
        }
    }
    emit(&mut ins, "mov", "rbx, 0", "clear borrow capture");
    emit(&mut ins, "adc", "rbx, 0", "borrow = 1 iff S < p");
    for i in 0..9 {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("load S{i}"),
        );
        emit(&mut ins, "mov", &format!("rdx, {}", d[i]), &format!("D{i}"));
        emit(&mut ins, "test", "rbx, rbx", "borrow?");
        emit(&mut ins, "cmovne", "rdx, rax", &format!("if S<p keep S{i}"));
        emit(
            &mut ins,
            "mov",
            &format!("{}, rdx", mem("rdi", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

pub fn render_x86(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised x86_64 full-reduction constant-multiply-mod corpus.".to_string(),
        "// T11.115.3: generated by tools/dev_corpus_cmul_real.py (do not edit).".to_string(),
        "//".to_string(),
        format!(
            "// z[0..{}] := (val c * a) MOD {}  for a < {}",
            n - 1,
            spec.name,
            spec.name
        ),
        format!("// modulus = {}", big_decimal(&spec.modulus)),
        "// ABI (System V): rdi = z, rsi = c, rdx = x.".to_string(),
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
    let entry_word = if entry == 0 {
        "word pc".to_string()
    } else {
        format!("word (pc + 0x{entry:x})")
    };
    format!(
        "`!z c x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = {entry_word} /\\\n                  C_ARGUMENTS [z; c; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (val c * a) MOD {name}))\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n                         R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name
    )
}

pub fn render_dev_moduli(specs: &[Spec]) -> String {
    let mut lines = vec![
        "(* T11.115.3 private development-corpus full-reduction constant-multiply-mod".to_string(),
        "   constants.  Generated by tools/dev_corpus_cmul_real.py. *)".to_string(),
        "open Hol_lib;;".to_string(),
        String::new(),
    ];
    let mut seen = std::collections::BTreeSet::new();
    for spec in specs {
        if seen.contains(&spec.name) {
            continue;
        }
        seen.insert(spec.name.clone());
        lines.push(format!(
            "let {} = new_definition `{} = {}`;;",
            spec.name,
            spec.name,
            big_decimal(&spec.modulus)
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

pub fn repo_relative(path: &Path) -> String {
    let root = repo_root();
    let root = fs::canonicalize(&root).unwrap_or(root);
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let abs = fs::canonicalize(&abs).unwrap_or(abs);
    match abs.strip_prefix(&root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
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

pub fn emit_x86(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = &spec.symbol;
    let ins = if spec.class == "p384_like_multi_limb" {
        x86_p384_instructions(spec)?
    } else {
        x86_p521_instructions(spec)?
    };
    if !assemble {
        return Err(
            "x86 cmul-real generation requires --assemble for layout-derived query offsets"
                .to_string(),
        );
    }
    let source = render_x86(symbol, spec, &ins);
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let o_path = out_dir.join(format!("{symbol}.o"));
    let rel_s = repo_relative(&s_path);
    let rel_o = repo_relative(&o_path);
    let cmd = vec![
        "clang".to_string(),
        "--target=x86_64-linux-gnu".to_string(),
        "-c".to_string(),
        rel_s,
        "-o".to_string(),
        rel_o,
    ];
    crate::tools::dev_corpus_common::run_checked(&cmd, Some(&repo_root()))?;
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
        (
            "odd_modulus",
            J::bool(crate::tools::dev_corpus_common::big_is_odd(&spec.modulus)),
        ),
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
        ("assembler_command", J::str(cmd.join(" "))),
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

pub fn selfcheck_x86(entries: &[Routine], out_dir: &Path, workdir: &Path, trials: usize) -> i32 {
    let mut rng = crate::tools::dev_corpus_common::Rng::new(1153);
    let x86_entries: Vec<&Routine> = entries.iter().filter(|e| e.arch == "x86").collect();
    if x86_entries.is_empty() {
        return 0;
    }
    let mut lines: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "#include <stdlib.h>".to_string(),
        "#include <string.h>".to_string(),
        "typedef unsigned __int128 u128;".to_string(),
    ];
    let mut wrappers: Vec<String> = vec![".intel_syntax noprefix".to_string(), ".text".to_string()];
    for entry in &x86_entries {
        let wrap = format!("wrap_{}", entry.symbol);
        lines.push(format!(
            "extern void {wrap}(uint64_t *, uint64_t, const uint64_t *);"
        ));
        wrappers.extend(vec![
            format!(".globl {wrap}"),
            format!(".type {wrap}, @function"),
            format!("{wrap}:"),
            "\tpush rbx".to_string(),
            "\tpush rbp".to_string(),
            "\tpush r12".to_string(),
            "\tpush r13".to_string(),
            "\tpush r14".to_string(),
            "\tpush r15".to_string(),
            format!("\tcall {}", entry.symbol),
            "\tpop r15".to_string(),
            "\tpop r14".to_string(),
            "\tpop r13".to_string(),
            "\tpop r12".to_string(),
            "\tpop rbp".to_string(),
            "\tpop rbx".to_string(),
            "\tret".to_string(),
        ]);
    }
    lines.push("int main(void) {".to_string());
    lines.push("  int rc = 0;".to_string());
    for entry in &x86_entries {
        let n = entry.n;
        let p = entry.modulus.clone();
        let r = big_pow2((64 * n) as u64);
        let mut case_set: std::collections::BTreeSet<ExactInt> = std::collections::BTreeSet::new();
        for a in [
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            p.sub(&big_from_u64(2)),
            p.sub(&big_from_u64(1)),
            p.floor_div(&big_from_u64(2)),
            p.sub(&big_from_u64(1)).floor_div(&big_from_u64(2)),
            r.sub(&big_from_u64(1)),
            r.sub(&big_from_u64(2)),
            r.floor_div(&big_from_u64(2)),
        ] {
            if !a.is_negative() && a < p {
                case_set.insert(a);
            }
        }
        let mut cases: Vec<ExactInt> = case_set.into_iter().collect();
        for _ in 0..trials {
            cases.push(rng.rand_below(&p));
        }
        let two64 = big_pow2(64);
        let mut cs = vec![
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            two64.sub(&big_from_u64(1)),
            two64.sub(&big_from_u64(2)),
        ];
        for _ in 0..4 {
            cs.push(rng.rand_below(&two64));
        }
        let exp: Vec<Vec<ExactInt>> = cases
            .iter()
            .map(|a| cs.iter().map(|c| big_mod_mul(c, a, &p)).collect())
            .collect();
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
        lines.push(format!(
            "    uint64_t cs[{}] = {{{}}};",
            cs.len(),
            cs.iter()
                .map(|x| format!("{}ULL", x.to_u64().expect("u64")))
                .collect::<Vec<_>>()
                .join(",")
        ));
        lines.push(format!(
            "    uint64_t expect[{}][{}][{n}] = {{",
            exp.len(),
            cs.len()
        ));
        for row in &exp {
            lines.push("      {".to_string());
            for val in row {
                let limbs = big_limbs_u64(val, n);
                lines.push(format!(
                    "        {{{}}},",
                    limbs
                        .iter()
                        .map(|x| format!("{x}ULL"))
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
            lines.push("      },".to_string());
        }
        lines.push("    };".to_string());
        let instr = entry
            .json
            .get("instructions_total")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        lines.push(format!("    uint64_t a[12], z[{}];", n + 2));
        lines.push(format!(
            "    for (size_t ai = 0; ai < {}; ai++) {{",
            cases.len()
        ));
        lines.push(format!(
            "      for (size_t ci = 0; ci < {}; ci++) {{",
            cs.len()
        ));
        lines.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) a[i] = cases[ai][i];"
        ));
        lines.push(format!(
            "        for (uint64_t i = 0; i < {}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;",
            n + 2
        ));
        lines.push(format!("        wrap_{}(z, cs[ci], a);", entry.symbol));
        lines.push("        int good = 1;".to_string());
        lines.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[ai][ci][i]) good = 0;"
        ));
        lines.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[ai][i]) good = 0;"
        ));
        lines.push(format!(
            "        if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{}] != 0xDEADBEEFCAFEBABEULL) good = 0;",
            n + 1
        ));
        lines.push(format!(
            "        if (!good) {{ printf(\"FAIL {} ai=%zu ci=%zu\\n\", ai, ci); rc = 1; break; }}",
            entry.symbol
        ));
        lines.push("      }".to_string());
        lines.push("      if (rc) break;".to_string());
        lines.push("    }".to_string());
        lines.push(format!(
            "    printf(\"cmul-real x86 n={n} symbol={} instructions={instr} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0])*{});",
            entry.symbol,
            cs.len()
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
        "cmul_real_harness.c",
        &(lines.join("\n") + "\n"),
        Some(("wrappers.S", &(wrappers.join("\n") + "\n"))),
        &objects,
        "cmul_real_harness",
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
    let mut out = root.join("research/dev-corpus/cmul-real");
    let mut x86_workdir = root.join(".bench/t111153/cmul_real_x86");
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
            println!("usage: dev_corpus_cmul_real [--assemble] [--selfcheck] [--trials N] [--out DIR] [--x86-workdir DIR]");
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
            eprintln!("dev_corpus_cmul_real: error: {message}");
            return code;
        }
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_cmul_real: {e}");
        return 1;
    }
    let specs = modulus_specs();
    let moduli_src = render_dev_moduli(&specs);
    let moduli_path = out_dir.join("dev_moduli_cmul_real.ml");
    if let Err(e) = fs::write(&moduli_path, &moduli_src) {
        eprintln!("cannot write {}: {e}", moduli_path.display());
        return 1;
    }
    let mut entries = Vec::new();
    for spec in &specs {
        match emit_x86(spec, &out_dir, assemble) {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let manifest = J::obj(vec![
        ("task", J::str("T11.115.3")),
        (
            "scheme",
            J::str("private synthetic full-reduction constant multiply mod"),
        ),
        (
            "modulus_family",
            J::str("p384-like pseudo-Mersenne and p521-like power-of-two-shift"),
        ),
        (
            "widths",
            J::arr(entries.iter().map(|e| e.json.clone()).collect()),
        ),
        ("dev_moduli_file", J::str("dev_moduli_cmul_real.ml")),
        (
            "dev_moduli_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&moduli_src)),
        ),
        ("dev_moduli_path", J::str("dev_moduli_cmul_real.ml")),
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
            J::obj(vec![
                ("arch", J::str("x86")),
                (
                    "task",
                    J::str(format!(
                        "x86.{}.{}",
                        e.symbol,
                        e.json
                            .get("theorem")
                            .and_then(|v| match v {
                                J::Str(s) => Some(s.clone()),
                                _ => None,
                            })
                            .unwrap_or_default()
                    )),
                ),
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
            J::str("research/dev-corpus/cmul-real/ query files"),
        ),
        (
            "source_targets",
            J::str(
                "private synthetic full-reduction cmul dev corpus (tools/dev_corpus_cmul_real.py)",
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
        let rc = selfcheck_x86(&entries, &out_dir, &x86_workdir, trials);
        return if rc != 0 { 1 } else { 0 };
    }
    0
}
