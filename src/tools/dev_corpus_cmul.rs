//! Native port of `tools/dev_corpus_cmul.py` (T11.131.6d).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::dev_corpus_common::{
    big_from_u64, big_hex, big_limbs_u64, big_mod_mul, big_pow2, emit, histogram, histogram_ins,
    parse_arm_disassembly, parse_x86_disassembly, ArmMachine, Ins, Rng, MASK64,
};
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const WIDTHS: [usize; 2] = [6, 9];
pub const C_FAMILY: u64 = 1;

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub n: usize,
    pub name: String,
    pub modulus: crate::tools::arith_derive::exact_int::ExactInt,
    pub c: u64,
    pub b: crate::tools::arith_derive::exact_int::ExactInt,
    pub family: String,
}

pub fn modulus_spec(n: usize) -> Result<Spec, String> {
    let modulus = big_pow2((64 * n) as u64).sub(&big_from_u64(C_FAMILY));
    if !crate::tools::dev_corpus_common::big_is_odd(&modulus) {
        return Err("internal: cmul modulus must be odd".to_string());
    }
    if modulus >= big_pow2((64 * n) as u64) {
        return Err("internal: cmul modulus must be below 2^(64n)".to_string());
    }
    Ok(Spec {
        n,
        name: format!("p_cmul_dev_n{n}"),
        modulus,
        c: C_FAMILY,
        b: big_pow2(64),
        family: "cmul_mersenne_pow2_minus_1".to_string(),
    })
}

pub fn x86_instructions(n: usize) -> Result<Vec<Ins>, String> {
    let data_regs = [
        "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rbx", "rbp", "rcx",
    ];
    if n > data_regs.len() {
        return Err(format!("x86 input register pool too small for n={n}"));
    }
    let loads = &data_regs[..n];
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    let mem = |reg: &str, off: usize| -> String {
        if off == 0 {
            format!("[{reg}]")
        } else {
            format!("[{reg}+{off}]")
        }
    };
    for i in 0..n {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", loads[i], mem("rdx", 8 * i)),
            &format!("load input limb {i}"),
        );
    }
    emit(&mut ins, "mov", "ebp, 0", "carry = 0");
    for i in 0..n {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", loads[i]),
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
            &format!("store product limb {i}"),
        );
    }
    // Fold the 64-bit high carry H: p = 2^(64n) - 1, so 2^(64n) == 1 (mod p)
    // and L + H == c*a (mod p).  The folded sum has at most one carry out;
    // adding that carry back and one conditional subtract of p yields the
    // canonical residue for every a < p.
    emit(&mut ins, "mov", "rax, [rdi]", "L_0");
    emit(&mut ins, "add", "rax, rbp", "L_0 + H");
    emit(&mut ins, "mov", "[rdi], rax", "store folded limb 0");
    for i in 1..n {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("L_{i}"),
        );
        emit(&mut ins, "adc", "rax, 0", &format!("L_{i} + fold carry"));
        emit(
            &mut ins,
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store folded limb {i}"),
        );
    }
    emit(&mut ins, "mov", "rcx, 0", "clear carry capture");
    emit(&mut ins, "adc", "rcx, 0", "C = fold carry out");
    emit(&mut ins, "mov", "rax, [rdi]", "X_0");
    emit(&mut ins, "add", "rax, rcx", "X_0 + C");
    emit(&mut ins, "mov", "[rdi], rax", "store Z_0");
    for i in 1..n {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("X_{i}"),
        );
        emit(&mut ins, "adc", "rax, 0", &format!("X_{i} + Z carry"));
        emit(
            &mut ins,
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store Z_{i}"),
        );
    }
    let d_regs = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rbx"];
    emit(&mut ins, "mov", "rax, [rdi]", "Z_0");
    emit(&mut ins, "add", "rax, 1", "D_0 = Z_0 + 1");
    emit(&mut ins, "mov", &format!("{}, rax", d_regs[0]), "");
    for i in 1..n {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("Z_{i}"),
        );
        emit(&mut ins, "adc", "rax, 0", &format!("D_{i} = Z_{i} + carry"));
        emit(&mut ins, "mov", &format!("{}, rax", d_regs[i]), "");
    }
    for i in 0..n {
        emit(
            &mut ins,
            "mov",
            &format!("rax, {}", mem("rdi", 8 * i)),
            &format!("Z_{i}"),
        );
        emit(
            &mut ins,
            "cmovc",
            &format!("rax, {}", d_regs[i]),
            &format!("if Z == p select Z+1 (== 0)"),
        );
        emit(
            &mut ins,
            "mov",
            &format!("{}, rax", mem("rdi", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

pub fn arm_instructions(n: usize) -> Vec<Ins> {
    let mut ins = Vec::new();
    let mem = |base: &str, off: usize| -> String {
        if off == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}, #0x{off:x}]")
        }
    };
    let inputs: Vec<String> = (0..n).map(|i| format!("x{}", 3 + i)).collect();
    for i in 0..n {
        emit(
            &mut ins,
            "ldr",
            &format!("{}, {}", inputs[i], mem("x2", 8 * i)),
            &format!("load input limb {i}"),
        );
    }
    emit(&mut ins, "mov", "x20, xzr", "carry = 0");
    for i in 0..n {
        emit(
            &mut ins,
            "mul",
            &format!("x21, {}, x1", inputs[i]),
            &format!("low(a_{i} * c)"),
        );
        emit(
            &mut ins,
            "umulh",
            &format!("x22, {}, x1", inputs[i]),
            &format!("high(a_{i} * c)"),
        );
        emit(
            &mut ins,
            "adds",
            "x21, x21, x20",
            &format!("low + carry limb {i}"),
        );
        emit(
            &mut ins,
            "adc",
            "x22, x22, xzr",
            &format!("high + carry-out limb {i}"),
        );
        emit(&mut ins, "mov", "x20, x22", &format!("next carry limb {i}"));
        emit(
            &mut ins,
            "str",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("store product limb {i}"),
        );
    }
    // Fold the high carry H via 2^(64n) == 1 (mod p), add the carry-out
    // back, then conditionally subtract p (all-ones) by selecting Z+1 when
    // Z == p; this yields the canonical residue for every a < p.
    emit(&mut ins, "ldr", "x21, [x0]", "L_0");
    emit(&mut ins, "adds", "x21, x21, x20", "L_0 + H");
    emit(&mut ins, "str", "x21, [x0]", "store folded limb 0");
    for i in 1..n {
        emit(
            &mut ins,
            "ldr",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("L_{i}"),
        );
        emit(
            &mut ins,
            "adcs",
            "x21, x21, xzr",
            &format!("L_{i} + fold carry"),
        );
        emit(
            &mut ins,
            "str",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("store folded limb {i}"),
        );
    }
    emit(&mut ins, "adc", "x20, xzr, xzr", "C = fold carry out");
    emit(&mut ins, "ldr", "x21, [x0]", "X_0");
    emit(&mut ins, "adds", "x21, x21, x20", "X_0 + C");
    emit(&mut ins, "str", "x21, [x0]", "store Z_0");
    for i in 1..n {
        emit(
            &mut ins,
            "ldr",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("X_{i}"),
        );
        emit(
            &mut ins,
            "adcs",
            "x21, x21, xzr",
            &format!("X_{i} + Z carry"),
        );
        emit(
            &mut ins,
            "str",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("store Z_{i}"),
        );
    }
    emit(&mut ins, "ldr", "x21, [x0]", "Z_0");
    emit(&mut ins, "adds", "x3, x21, #1", "D_0 = Z_0 + 1");
    for i in 1..n {
        emit(
            &mut ins,
            "ldr",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("Z_{i}"),
        );
        emit(
            &mut ins,
            "adcs",
            &format!("x{}, x21, xzr", 3 + i),
            &format!("D_{i} = Z_{i} + carry"),
        );
    }
    for i in 0..n {
        emit(
            &mut ins,
            "ldr",
            &format!("x21, {}", mem("x0", 8 * i)),
            &format!("Z_{i}"),
        );
        emit(
            &mut ins,
            "csel",
            &format!("x22, x{}, x21, cs", 3 + i),
            &format!("if Z == p select Z+1 (== 0)"),
        );
        emit(
            &mut ins,
            "str",
            &format!("x22, {}", mem("x0", 8 * i)),
            &format!("store result limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    ins
}

pub fn render_arm(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised constant-multiply-mod development corpus.".to_string(),
        "// T11.114.2: generated by tools/dev_corpus_cmul.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := (val c * a) MOD {}", n - 1, spec.name),
        format!("// with {} = 2^{} - {} (odd).", spec.name, 64 * n, spec.c),
        "//".to_string(),
        "// ABI: x0 = z, x1 = c (64-bit word), x2 = x (input bignum).".to_string(),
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

pub fn render_x86(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised x86_64 constant-multiply-mod development corpus.".to_string(),
        "// T11.114.2: generated by tools/dev_corpus_cmul.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := (val c * a) MOD {}", n - 1, spec.name),
        format!("// with {} = 2^{} - {} (odd).", spec.name, 64 * n, spec.c),
        "//".to_string(),
        "// ABI (System V): rdi = z, rsi = c (64-bit word), rdx = x.".to_string(),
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
        "`!z c x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) bignum_cmul_dev_n{n}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; c; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (val c * a) MOD {name}))\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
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
    let entry_word = if entry == 0 {
        "word pc".to_string()
    } else {
        format!("word (pc + 0x{entry:x})")
    };
    format!(
        "`!z c x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = {entry_word} /\\\n                  C_ARGUMENTS [z; c; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (val c * a) MOD {name}))\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP;\n                         R8; R9; R10; R11; R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name
    )
}

pub fn render_dev_moduli(specs: &[Spec]) -> String {
    let mut lines = vec![
        "(* T11.114.2 private development-corpus constant-multiply-mod constants.".to_string(),
        "   Generated by tools/dev_corpus_cmul.py.  Each modulus is".to_string(),
        "   p_n = 2^(64 n) - 1 (odd), so B = 2^64 satisfies B^n == 1 (mod p_n). *)".to_string(),
        "open Hol_lib;;".to_string(),
        String::new(),
    ];
    for spec in specs {
        lines.push(format!(
            "let {} = new_definition `{} = {}`;;",
            spec.name,
            spec.name,
            crate::tools::dev_corpus_common::big_decimal(&spec.modulus)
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
    pub modulus: crate::tools::arith_derive::exact_int::ExactInt,
    pub object: String,
    pub json: J,
}

pub fn emit_arm(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = format!("bignum_cmul_dev_n{n}");
    let ins = arm_instructions(n);
    let executed = ins.len() - 1;
    let source = render_arm(&symbol, spec, &ins);
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_arm_query(spec, executed);
    let q_path = out_dir.join(format!("query_cmul_dev_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let mut entry = J::obj(vec![
        ("arch", J::str("arm")),
        ("n", J::int(n as i64)),
        ("symbol", J::str(&symbol)),
        ("modulus_name", J::str(&spec.name)),
        (
            "modulus_decimal",
            J::str(crate::tools::dev_corpus_common::big_decimal(&spec.modulus)),
        ),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::int(spec.c as i64)),
        (
            "B_decimal",
            J::str(crate::tools::dev_corpus_common::big_decimal(&spec.b)),
        ),
        (
            "odd_modulus",
            J::bool(crate::tools::dev_corpus_common::big_is_odd(&spec.modulus)),
        ),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_cmul_dev_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("P_CMUL_DEV_N{n}_CORRECT"))),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(format!("P_CMUL_DEV_N{n}_EXEC"))),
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
        let rel_s = repo_relative(&s_path);
        let rel_o = repo_relative(&o_path);
        let cmd = vec![
            "clang".to_string(),
            "--target=aarch64-linux-gnu".to_string(),
            "-c".to_string(),
            rel_s,
            "-o".to_string(),
            rel_o,
        ];
        crate::tools::dev_corpus_common::run_checked(&cmd, Some(&repo_root()))?;
        entry.insert("assembler_command", J::str(cmd.join(" ")));
        let out = crate::tools::dev_corpus_common::run_checked(
            &[
                "llvm-objdump".to_string(),
                "-d".to_string(),
                o_path.to_string_lossy().into_owned(),
            ],
            None,
        )?;
        let dis = parse_arm_disassembly(&out.stdout_lossy());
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
                "ARM n={n}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
        if dis.last().map(|(m, _)| m.as_str()) != Some("ret") {
            return Err(format!("ARM n={n}: final instruction is not ret"));
        }
    }
    Ok(Routine {
        arch: "arm".to_string(),
        n,
        symbol,
        modulus: spec.modulus.clone(),
        object: format!("bignum_cmul_dev_n{n}.o"),
        json: entry,
    })
}

pub fn emit_x86(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = format!("bignum_cmul_x86_n{n}");
    let ins = x86_instructions(n)?;
    if !assemble {
        return Err(
            "x86 cmul generation requires --assemble for layout-derived query offsets".to_string(),
        );
    }
    let source = render_x86(&symbol, spec, &ins);
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let o_path = out_dir.join(format!("{symbol}.o"));
    let rel_s = repo_relative(&s_path);
    let rel_o = repo_relative(&o_path);
    let x86_cmd = vec![
        "clang".to_string(),
        "--target=x86_64-linux-gnu".to_string(),
        "-c".to_string(),
        rel_s,
        "-o".to_string(),
        rel_o,
    ];
    crate::tools::dev_corpus_common::run_checked(&x86_cmd, Some(&repo_root()))?;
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
            "x86 n={n}: disassembly has {} instructions, source has {}",
            decoded.len(),
            ins.len()
        ));
    }
    if decoded.last().map(|s| s.mnemonic.as_str()) != Some("ret") {
        return Err(format!("x86 n={n}: final instruction is not ret"));
    }
    let layout = crate::tools::dev_corpus_common::x86_layout(&decoded, "x86: no ret")?;
    let query = render_x86_query(spec, &symbol, layout.entry, layout.span, layout.end);
    let q_path = out_dir.join(format!("query_x86_cmul_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let entry = J::obj(vec![
        ("arch", J::str("x86")),
        ("n", J::int(n as i64)),
        ("symbol", J::str(&symbol)),
        ("modulus_name", J::str(&spec.name)),
        (
            "modulus_decimal",
            J::str(crate::tools::dev_corpus_common::big_decimal(&spec.modulus)),
        ),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::int(spec.c as i64)),
        (
            "B_decimal",
            J::str(crate::tools::dev_corpus_common::big_decimal(&spec.b)),
        ),
        (
            "odd_modulus",
            J::bool(crate::tools::dev_corpus_common::big_is_odd(&spec.modulus)),
        ),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_x86_cmul_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("P_CMUL_X86_N{n}_CORRECT"))),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(format!("P_CMUL_X86_N{n}_EXEC"))),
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
        ("assembler_command", J::str(x86_cmd.join(" "))),
        ("disasm_instruction_count", J::int(decoded.len() as i64)),
        (
            "disasm_histogram",
            json_histogram(&histogram(decoded.iter().map(|s| s.mnemonic.clone()))),
        ),
    ]);
    Ok(Routine {
        arch: "x86".to_string(),
        n,
        symbol,
        modulus: spec.modulus.clone(),
        object: format!("bignum_cmul_x86_n{n}.o"),
        json: entry,
    })
}

pub fn json_histogram(map: &std::collections::BTreeMap<String, i64>) -> J {
    J::obj(map.iter().map(|(k, v)| (k.clone(), J::int(*v))))
}

pub fn selfcheck_arm(entries: &[Routine], out_dir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(1142);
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
        let guard_max = p.clone();
        let mut cases: Vec<crate::tools::arith_derive::exact_int::ExactInt> = Vec::new();
        for a in [
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            guard_max.sub(&big_from_u64(2)),
            guard_max.sub(&big_from_u64(1)),
        ] {
            if !a.is_negative() && a < guard_max {
                cases.push(a);
            }
        }
        for _ in 0..trials {
            cases.push(rng.rand_below(&guard_max));
        }
        let two64 = big_pow2(64);
        let mut cs: Vec<crate::tools::arith_derive::exact_int::ExactInt> = vec![
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            two64.sub(&big_from_u64(1)),
            two64.sub(&big_from_u64(2)),
        ];
        for _ in 0..3 {
            cs.push(rng.rand_below(&two64));
        }
        let mut ok = 0i64;
        for a in &cases {
            for c in &cs {
                let got = match simulate_arm_cmul(&ins, n, a, c, 0x20000, 0x10000) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{e}");
                        return 1;
                    }
                };
                let want = big_mod_mul(c, a, &p);
                if got == want {
                    ok += 1;
                } else {
                    failures += 1;
                    println!(
                        "ARM n={n} MISMATCH a={} c={} got={} want={}",
                        big_hex(a),
                        big_hex(c),
                        big_hex(&got),
                        big_hex(&want)
                    );
                    break;
                }
            }
            if failures != 0 {
                break;
            }
        }
        println!(
            "cmul arm n={n} instructions={} cases={} ok={ok}",
            ins.len(),
            cases.len() * cs.len()
        );
    }
    if failures != 0 {
        1
    } else {
        0
    }
}

pub fn simulate_arm_cmul(
    instructions: &[(String, String)],
    n: usize,
    a: &crate::tools::arith_derive::exact_int::ExactInt,
    c: &crate::tools::arith_derive::exact_int::ExactInt,
    in_ptr: i64,
    out_ptr: i64,
) -> Result<crate::tools::arith_derive::exact_int::ExactInt, String> {
    let mut machine = ArmMachine::new();
    machine.set_reg(0, out_ptr as u64);
    machine.set_reg(1, crate::tools::dev_corpus_common::big_to_low_u64(c));
    machine.set_reg(2, in_ptr as u64);
    machine.load_input(in_ptr, a, n);
    machine.execute(instructions)?;
    Ok(machine.output(out_ptr, n))
}

pub fn selfcheck_x86(entries: &[Routine], out_dir: &Path, workdir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(1142);
    let x86_entries: Vec<&Routine> = entries.iter().filter(|e| e.arch == "x86").collect();
    let mut base: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "#include <stdlib.h>".to_string(),
        "#include <string.h>".to_string(),
        "typedef unsigned __int128 u128;".to_string(),
    ];
    let mut wrappers: Vec<String> = vec![".intel_syntax noprefix".to_string(), ".text".to_string()];
    for entry in &x86_entries {
        let wrap = format!("wrap_{}", entry.symbol);
        base.push(format!(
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
    base.push("int main(void) {".to_string());
    base.push("  int rc = 0;".to_string());
    for entry in &x86_entries {
        let n = entry.n;
        let p = entry.modulus.clone();
        let guard_max = p.clone();
        let mut cases = Vec::new();
        for a in [
            big_from_u64(0),
            big_from_u64(1),
            big_from_u64(2),
            big_from_u64(3),
            guard_max.sub(&big_from_u64(2)),
            guard_max.sub(&big_from_u64(1)),
        ] {
            if !a.is_negative() && a < guard_max {
                cases.push(a);
            }
        }
        for _ in 0..trials {
            cases.push(rng.rand_below(&guard_max));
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
        for _ in 0..3 {
            cs.push(rng.rand_below(&two64));
        }
        let exp: Vec<Vec<_>> = cases
            .iter()
            .map(|a| cs.iter().map(|c| big_mod_mul(c, a, &p)).collect())
            .collect();
        base.push("  {".to_string());
        base.push(format!("    uint64_t cases[{}][{n}] = {{", cases.len()));
        for a in &cases {
            let limbs = big_limbs_u64(a, n);
            base.push(format!(
                "      {{{}}},",
                limbs
                    .iter()
                    .map(|x| format!("{x}ULL"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        base.push("    };".to_string());
        base.push(format!(
            "    uint64_t cs[{}] = {{{}}};",
            cs.len(),
            cs.iter()
                .map(|x| format!("{}ULL", big_to_u64_exact(x)))
                .collect::<Vec<_>>()
                .join(",")
        ));
        base.push(format!(
            "    uint64_t expect[{}][{}][{n}] = {{",
            exp.len(),
            cs.len()
        ));
        for row in &exp {
            base.push("      {".to_string());
            for val in row {
                let limbs = big_limbs_u64(val, n);
                base.push(format!(
                    "        {{{}}},",
                    limbs
                        .iter()
                        .map(|x| format!("{x}ULL"))
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
            base.push("      },".to_string());
        }
        base.push("    };".to_string());
        base.push("    uint64_t a[16], z[18];".to_string());
        base.push(format!(
            "    for (size_t ai = 0; ai < {}; ai++) {{",
            cases.len()
        ));
        base.push(format!(
            "      for (size_t ci = 0; ci < {}; ci++) {{",
            cs.len()
        ));
        base.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) a[i] = cases[ai][i];"
        ));
        base.push(format!(
            "        for (uint64_t i = 0; i < {}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;",
            n + 2
        ));
        base.push(format!("        wrap_{}(z, cs[ci], a);", entry.symbol));
        base.push("        int good = 1;".to_string());
        base.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[ai][ci][i]) good = 0;"
        ));
        base.push(format!(
            "        for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[ai][i]) good = 0;"
        ));
        base.push(format!(
            "        if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{}] != 0xDEADBEEFCAFEBABEULL) good = 0;",
            n + 1
        ));
        base.push(format!(
            "        if (!good) {{ printf(\"FAIL {} ai=%zu ci=%zu\\n\", ai, ci); rc = 1; break; }}",
            entry.symbol
        ));
        base.push("      }".to_string());
        base.push("      if (rc) break;".to_string());
        base.push("    }".to_string());
        base.push(format!(
            "    printf(\"cmul x86 n={n} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0])*{});",
            cs.len()
        ));
        base.push("  }".to_string());
    }
    base.push("  return rc;".to_string());
    base.push("}".to_string());
    let objects: Vec<String> = x86_entries
        .iter()
        .map(|e| out_dir.join(&e.object).to_string_lossy().into_owned())
        .collect();
    let output = match crate::tools::dev_corpus_common::build_and_run_c(
        workdir,
        "cmul_harness.c",
        &(base.join("\n") + "\n"),
        Some(("wrappers.S", &(wrappers.join("\n") + "\n"))),
        &objects,
        "cmul_harness",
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

fn big_to_u64_exact(v: &crate::tools::arith_derive::exact_int::ExactInt) -> u64 {
    v.to_u64().expect("u64 constant")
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
    let mut trials: usize = 8;
    let root = repo_root();
    let mut out = root.join("research/dev-corpus/cmul");
    let mut x86_workdir = root.join(".bench/t111142/cmul_x86");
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
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err((code, message)) => {
            eprintln!("dev_corpus_cmul: error: {message}");
            return code;
        }
    };
    let (assemble, selfcheck, trials, out_dir, x86_workdir) = match args {
        Args::Help => {
            println!("usage: dev_corpus_cmul [--assemble] [--selfcheck] [--trials N] [--out DIR] [--x86-workdir DIR]");
            return 0;
        }
        Args::Run {
            assemble,
            selfcheck,
            trials,
            out,
            x86_workdir,
        } => (assemble, selfcheck, trials, out, x86_workdir),
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_cmul: {e}");
        return 1;
    }
    let specs: Vec<Spec> = match WIDTHS.iter().map(|n| modulus_spec(*n)).collect() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let moduli_path = out_dir.join("dev_moduli_cmul.ml");
    let moduli_src = render_dev_moduli(&specs);
    if let Err(e) = fs::write(&moduli_path, &moduli_src) {
        eprintln!("cannot write {}: {e}", moduli_path.display());
        return 1;
    }
    let mut entries: Vec<Routine> = Vec::new();
    for spec in &specs {
        match emit_arm(spec, &out_dir, assemble) {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
        match emit_x86(spec, &out_dir, assemble) {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let manifest = J::obj(vec![
        ("task", J::str("T11.114.2 + T11.136.5")),
        ("scheme", J::str("private synthetic full-reduction constant multiply mod")),
        (
            "modulus_family",
            J::str("p_n = 2^(64n) - 1 (odd; fixed family constant C = 1)"),
        ),
        (
            "fixed_constant",
            J::str("C = 1; B^n = p_n + 1 == 1 (mod p_n)"),
        ),
        (
            "stream",
            J::str("schoolbook scalar product with 64-bit high carry; fold the high carry via B^n == 1 (mod p_n), add the fold carry back and conditionally subtract p_n; full-reduction guard a < p_n"),
        ),
        (
            "widths",
            J::arr(entries.iter().map(|e| e.json.clone()).collect()),
        ),
        ("dev_moduli_file", J::str("dev_moduli_cmul.ml")),
        (
            "dev_moduli_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&moduli_src)),
        ),
        ("dev_moduli_path", J::str("dev_moduli_cmul.ml")),
    ]);
    let manifest_path = out_dir.join("manifest.json");
    let manifest_text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    if let Err(e) = fs::write(&manifest_path, &manifest_text) {
        eprintln!("cannot write {}: {e}", manifest_path.display());
        return 1;
    }
    let sealed_tasks: Vec<J> = entries
        .iter()
        .map(|e| {
            let arch = e
                .json
                .get("arch")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let symbol = e.symbol.clone();
            let theorem = e
                .json
                .get("theorem")
                .and_then(|v| match v {
                    J::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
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
                ("arch", J::str(arch.clone())),
                ("task", J::str(format!("{arch}.{symbol}.{theorem}"))),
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
            J::str("research/dev-corpus/cmul/ query files"),
        ),
        (
            "source_targets",
            J::str("private synthetic dev corpus (tools/dev_corpus_cmul.py)"),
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
