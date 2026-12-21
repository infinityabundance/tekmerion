//! Native port of `tools/dev_corpus_tomont.py` (T11.131.6d).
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

pub const WIDTHS: [usize; 2] = [6, 9];
pub const C: u64 = 3;

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub n: usize,
    pub name: String,
    pub modulus: ExactInt,
    pub c: u64,
    pub r: ExactInt,
    pub family: String,
}

pub fn modulus_spec(n: usize) -> Result<Spec, String> {
    let modulus = big_pow2((64 * n) as u64).sub(&big_from_u64(C));
    if !big_is_odd(&modulus) {
        return Err("internal: tomont modulus must be odd".to_string());
    }
    if big_pow2((64 * n) as u64) <= modulus {
        return Err("internal: tomont modulus must be below 2^(64n)".to_string());
    }
    Ok(Spec {
        n,
        name: format!("p_tomont_dev_n{n}"),
        modulus,
        c: C,
        r: big_pow2((64 * n) as u64),
        family: "tomont_pow2_minus_3".to_string(),
    })
}

pub fn arm_instructions(n: usize) -> Result<Vec<Ins>, String> {
    let d: Vec<String> = (0..n).map(|i| format!("x{}", 2 + i)).collect();
    let mut pool: Vec<String> = vec!["x1".to_string()];
    pool.extend((11..30).map(|i| format!("x{i}")));
    if pool.len() < 2 * n + 2 {
        return Err(format!("ARM register pool too small for n={n}"));
    }
    let e: Vec<String> = pool[..n].to_vec();
    let f: Vec<String> = pool[n..2 * n].to_vec();
    let c1 = &pool[2 * n];
    let c2 = &pool[2 * n + 1];
    let mut ins = Vec::new();
    let mem = |base: &str, off: usize| -> String {
        if off == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}, #0x{off:x}]")
        }
    };
    for i in 0..n {
        emit(
            &mut ins,
            "ldr",
            &format!("{}, {}", d[i], mem("x1", 8 * i)),
            &format!("input limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, #0x{:x}", e[0], d[0], C),
        "x_0 + C",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, xzr", e[i], d[i]),
            &format!("x_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, xzr, xzr"),
        "carry-out of x + C",
    );
    emit(&mut ins, "cmp", &format!("{c1}, #0x0"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "csel",
            &format!("{}, {}, {}, ne", d[i], e[i], d[i]),
            &format!("normalised limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, {}", e[0], d[0], d[0]),
        "sum limb 0",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, {}", e[i], d[i], d[i]),
            &format!("sum limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, xzr, xzr"),
        "carry-out of d + d",
    );
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, #0x{:x}", f[0], e[0], C),
        "sum_0 + C",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, xzr", f[i], e[i]),
            &format!("sum_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c2}, xzr, xzr"),
        "carry-out of sum + C",
    );
    emit(&mut ins, "add", &format!("{c1}, {c1}, {c2}"), "");
    emit(&mut ins, "cmp", &format!("{c1}, #0x0"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "csel",
            &format!("{}, {}, {}, ne", e[i], f[i], e[i]),
            &format!("first add result {i}"),
        );
    }
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, {}", f[0], e[0], d[0]),
        "sum limb 0",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, {}", f[i], e[i], d[i]),
            &format!("sum limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, xzr, xzr"),
        "carry-out of e + d",
    );
    emit(
        &mut ins,
        "adds",
        &format!("{}, {}, #0x{:x}", e[0], f[0], C),
        "sum_0 + C",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "adcs",
            &format!("{}, {}, xzr", e[i], f[i]),
            &format!("sum_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c2}, xzr, xzr"),
        "carry-out of sum + C",
    );
    emit(&mut ins, "add", &format!("{c1}, {c1}, {c2}"), "");
    emit(&mut ins, "cmp", &format!("{c1}, #0x0"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "csel",
            &format!("{}, {}, {}, ne", e[i], e[i], f[i]),
            &format!("final limb {i}"),
        );
    }
    for i in 0..n {
        emit(
            &mut ins,
            "str",
            &format!("{}, {}", e[i], mem("x0", 8 * i)),
            &format!("output limb {i}"),
        );
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

pub fn x86_instructions(n: usize) -> Result<(Vec<Ins>, Vec<String>), String> {
    if n != 6 {
        return Err("x86 private tomont corpus is generated for n=6".to_string());
    }
    let data = [
        "rax", "rbx", "rcx", "rdx", "rsi", "rbp", "r8", "r9", "r10", "r11", "r12", "r13", "r14",
        "r15",
    ];
    let non_rsi: Vec<&str> = data.iter().copied().filter(|r| *r != "rsi").collect();
    let e = &non_rsi[..n];
    let f = &non_rsi[n..2 * n];
    let c1 = non_rsi[2 * n];
    let c2 = "rsi";
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    let callee_saved: Vec<String> = ["rbx", "rbp", "r12", "r13", "r14", "r15"]
        .iter()
        .filter(|r| e.contains(r) || f.contains(r) || **r == c1 || **r == c2)
        .map(|s| s.to_string())
        .collect();
    for r in &callee_saved {
        emit(&mut ins, "push", r, "save callee-saved");
    }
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
            &format!("{}, {}", e[i], mem("rsi", 8 * i)),
            &format!("input limb {i}"),
        );
    }
    emit(
        &mut ins,
        "mov",
        &format!("{c1}, 0"),
        "clear carry materialiser",
    );
    emit(&mut ins, "mov", &format!("{}, {}", f[0], e[0]), "");
    emit(&mut ins, "add", &format!("{}, {}", f[0], C), "x_0 + C");
    for i in 1..n {
        emit(&mut ins, "mov", &format!("{}, {}", f[i], e[i]), "");
        emit(
            &mut ins,
            "adc",
            &format!("{}, 0", f[i]),
            &format!("x_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, {c1}"),
        "carry-out of x + C",
    );
    emit(&mut ins, "test", &format!("{c1}, {c1}"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "cmovne",
            &format!("{}, {}", e[i], f[i]),
            &format!("normalised limb {i}"),
        );
    }
    for i in 0..n {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", mem("rdi", 8 * i), e[i]),
            &format!("store normalised limb {i}"),
        );
    }
    emit(&mut ins, "mov", &format!("{c1}, 0"), "");
    emit(&mut ins, "mov", &format!("{}, {}", e[0], mem("rdi", 0)), "");
    emit(
        &mut ins,
        "add",
        &format!("{}, {}", e[0], e[0]),
        "sum limb 0",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", e[i], mem("rdi", 8 * i)),
            "",
        );
        emit(
            &mut ins,
            "adc",
            &format!("{}, {}", e[i], e[i]),
            &format!("sum limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, {c1}"),
        "carry-out of d + d",
    );
    emit(
        &mut ins,
        "mov",
        &format!("{c2}, 0"),
        "clear carry materialiser",
    );
    emit(&mut ins, "mov", &format!("{}, {}", f[0], e[0]), "");
    emit(&mut ins, "add", &format!("{}, {}", f[0], C), "sum_0 + C");
    for i in 1..n {
        emit(&mut ins, "mov", &format!("{}, {}", f[i], e[i]), "");
        emit(
            &mut ins,
            "adc",
            &format!("{}, 0", f[i]),
            &format!("sum_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c2}, {c2}"),
        "carry-out of sum + C",
    );
    emit(&mut ins, "add", &format!("{c1}, {c2}"), "");
    emit(&mut ins, "test", &format!("{c1}, {c1}"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "cmovne",
            &format!("{}, {}", e[i], f[i]),
            &format!("first add result {i}"),
        );
    }
    emit(&mut ins, "mov", &format!("{c1}, 0"), "");
    emit(&mut ins, "mov", &format!("{}, {}", f[0], mem("rdi", 0)), "");
    emit(
        &mut ins,
        "add",
        &format!("{}, {}", f[0], e[0]),
        "sum limb 0",
    );
    for i in 1..n {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", f[i], mem("rdi", 8 * i)),
            "",
        );
        emit(
            &mut ins,
            "adc",
            &format!("{}, {}", f[i], e[i]),
            &format!("sum limb {i}"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c1}, {c1}"),
        "carry-out of e + d",
    );
    emit(
        &mut ins,
        "mov",
        &format!("{c2}, 0"),
        "clear carry materialiser",
    );
    emit(&mut ins, "mov", &format!("{}, {}", e[0], f[0]), "");
    emit(&mut ins, "add", &format!("{}, {}", e[0], C), "sum_0 + C");
    for i in 1..n {
        emit(&mut ins, "mov", &format!("{}, {}", e[i], f[i]), "");
        emit(
            &mut ins,
            "adc",
            &format!("{}, 0", e[i]),
            &format!("sum_{i} + carry"),
        );
    }
    emit(
        &mut ins,
        "adc",
        &format!("{c2}, {c2}"),
        "carry-out of sum + C",
    );
    emit(&mut ins, "add", &format!("{c1}, {c2}"), "");
    emit(&mut ins, "test", &format!("{c1}, {c1}"), "");
    for i in 0..n {
        emit(
            &mut ins,
            "cmovne",
            &format!("{}, {}", f[i], e[i]),
            &format!("final limb {i}"),
        );
    }
    for i in 0..n {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", mem("rdi", 8 * i), f[i]),
            &format!("output limb {i}"),
        );
    }
    for r in callee_saved.iter().rev() {
        emit(&mut ins, "pop", r, "restore callee-saved");
    }
    emit(&mut ins, "ret", "", "");
    Ok((ins, callee_saved))
}

pub fn render_arm(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised forward-Montgomery-conversion development corpus.".to_string(),
        "// T11.114.1: generated by tools/dev_corpus_tomont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := (2^{} * a) MOD {}", n - 1, 64 * n, spec.name),
        format!("// with {} = 2^{} - {} (odd).", spec.name, 64 * n, spec.c),
        "// The forward conversion equals (3 * a) MOD p on this family; the routine".to_string(),
        "// normalises the input and composes two reference modular additions.".to_string(),
        "//".to_string(),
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

pub fn render_x86(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let mut lines = vec![
        "// Private synthesised x86_64 forward-Montgomery-conversion development corpus."
            .to_string(),
        "// T11.114.1: generated by tools/dev_corpus_tomont.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := (2^{} * a) MOD {}", n - 1, 64 * n, spec.name),
        format!("// with {} = 2^{} - {} (odd).", spec.name, 64 * n, spec.c),
        "//".to_string(),
        "// ABI (System V): rdi = z, rsi = a.  The output buffer is used as".to_string(),
        "// intermediate storage for the normalised operand until the final write.".to_string(),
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
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) bignum_tomont_dev_n{n}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  bignum_from_memory (z,{n}) s =\n                      (2 EXP {bits} * a) MOD {name})\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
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

pub fn render_dev_moduli(specs: &[Spec]) -> String {
    let mut lines = vec![
        "(* T11.114.1 private development-corpus forward-Montgomery modulus constants.".to_string(),
        "   Generated by tools/dev_corpus_tomont.py.  Each is an odd modulus".to_string(),
        "   p = 2^(64n) - 3, so R = 2^(64n) = p + 3 is invertible modulo p. *)".to_string(),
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
    lines.join("\n")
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
    let symbol = format!("bignum_tomont_dev_n{n}");
    let ins = arm_instructions(n)?;
    let executed = ins.len() - 1;
    let source = render_arm(&symbol, spec, &ins);
    let s_path = out_dir.join(format!("{symbol}.S"));
    fs::write(&s_path, &source).map_err(|e| format!("cannot write {}: {e}", s_path.display()))?;
    let query = render_arm_query(spec, executed);
    let q_path = out_dir.join(format!("query_tomont_dev_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let mut entry = J::obj(vec![
        ("arch", J::str("arm")),
        ("n", J::int(n as i64)),
        ("symbol", J::str(&symbol)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::int(spec.c as i64)),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        (
            "forward_factor_mod_p",
            J::uint(
                big_mod(&spec.r, &spec.modulus)
                    .to_u64()
                    .expect("residue fits"),
            ),
        ),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_tomont_dev_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("P_TOMONT_DEV_N{n}_CORRECT"))),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(format!("P_TOMONT_DEV_N{n}_EXEC"))),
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
                "ARM n={n}: disassembly has {} instructions, source has {}",
                dis.len(),
                ins.len()
            ));
        }
    }
    Ok(Routine {
        arch: "arm".to_string(),
        n,
        symbol,
        modulus: spec.modulus.clone(),
        object: format!("bignum_tomont_dev_n{n}.o"),
        json: entry,
    })
}

pub fn emit_x86(spec: &Spec, out_dir: &Path, assemble: bool) -> Result<Routine, String> {
    let n = spec.n;
    let symbol = format!("bignum_tomont_x86_n{n}");
    let (ins, _callee) = x86_instructions(n)?;
    if !assemble {
        return Err(
            "x86 tomont generation requires --assemble for layout-derived query offsets"
                .to_string(),
        );
    }
    let source = render_x86(&symbol, spec, &ins);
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
            "x86 n={n}: disassembly has {} instructions, source has {}",
            decoded.len(),
            ins.len()
        ));
    }
    if decoded.last().map(|s| s.mnemonic.as_str()) != Some("ret") {
        return Err(format!("x86 n={n}: final instruction is not ret"));
    }
    let layout = x86_layout(&decoded, "x86: no ret")?;
    let query = render_x86_query(spec, &symbol, layout.entry, layout.span, layout.end);
    let q_path = out_dir.join(format!("query_x86_tomont_n{n}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let entry = J::obj(vec![
        ("arch", J::str("x86")),
        ("n", J::int(n as i64)),
        ("symbol", J::str(&symbol)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("C_decimal", J::int(spec.c as i64)),
        ("R_decimal", J::str(big_decimal(&spec.r))),
        ("odd_modulus", J::bool(big_is_odd(&spec.modulus))),
        (
            "forward_factor_mod_p",
            J::uint(
                big_mod(&spec.r, &spec.modulus)
                    .to_u64()
                    .expect("residue fits"),
            ),
        ),
        ("family", J::str(&spec.family)),
        ("source", J::str(format!("{symbol}.S"))),
        (
            "source_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&source)),
        ),
        ("query", J::str(format!("query_x86_tomont_n{n}.txt"))),
        (
            "query_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&query)),
        ),
        ("theorem", J::str(format!("P_TOMONT_X86_N{n}_CORRECT"))),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("exec_name", J::str(format!("P_TOMONT_X86_N{n}_EXEC"))),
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
        symbol,
        modulus: spec.modulus.clone(),
        object: format!("bignum_tomont_x86_n{n}.o"),
        json: entry,
    })
}

pub fn selfcheck_arm(entries: &[Routine], out_dir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(1141);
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
        let mut cases = Vec::new();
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
        ] {
            if !a.is_negative() && a < r {
                cases.push(a);
            }
        }
        for _ in 0..trials {
            cases.push(rng.rand_below(&r));
        }
        let mut ok = 0i64;
        for a in &cases {
            let got = match simulate_arm_tomont(&ins, n, a, 0x20000, 0x10000) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let want = big_mod_mul(a, &r, &p);
            if got == want {
                ok += 1;
            } else {
                failures += 1;
                println!(
                    "ARM n={n} MISMATCH a={} got={} want={}",
                    big_hex(a),
                    big_hex(&got),
                    big_hex(&want)
                );
                break;
            }
        }
        println!(
            "tomont arm n={n} instructions={} cases={} ok={ok}",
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

fn simulate_arm_tomont(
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
    let mut rng = Rng::new(1141);
    let x86_entries: Vec<&Routine> = entries.iter().filter(|e| e.arch == "x86").collect();
    let mut lines: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "#include <stdlib.h>".to_string(),
        "#include <string.h>".to_string(),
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
        let mut cases = Vec::new();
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
        ] {
            if !a.is_negative() && a < r {
                cases.push(a);
            }
        }
        for _ in 0..trials {
            cases.push(rng.rand_below(&r));
        }
        let exp: Vec<ExactInt> = cases.iter().map(|a| big_mod_mul(a, &r, &p)).collect();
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
            "    printf(\"tomont x86 n={n} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0]));"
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
        "tomont_harness.c",
        &(lines.join("\n") + "\n"),
        None,
        &objects,
        "tomont_harness",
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
    let mut out = root.join("research/dev-corpus/tomont");
    let mut x86_workdir = root.join(".bench/t111141/tomont_x86");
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
            println!("usage: dev_corpus_tomont [--assemble] [--selfcheck] [--trials N] [--out DIR] [--x86-workdir DIR]");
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
            eprintln!("dev_corpus_tomont: error: {message}");
            return code;
        }
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_tomont: {e}");
        return 1;
    }
    let specs: Vec<Spec> = match WIDTHS.iter().map(|n| modulus_spec(*n)).collect() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let moduli_src = render_dev_moduli(&specs);
    if let Err(e) = fs::write(out_dir.join("dev_moduli_tomont.ml"), &moduli_src) {
        eprintln!("{e}");
        return 1;
    }
    let mut entries = Vec::new();
    for spec in &specs {
        match emit_arm(spec, &out_dir, assemble) {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
        if spec.n == 6 {
            match emit_x86(spec, &out_dir, assemble) {
                Ok(e) => entries.push(e),
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            }
        }
    }
    let manifest = J::obj(vec![
        ("task", J::str("T11.114.1")),
        (
            "scheme",
            J::str("private synthetic forward Montgomery conversion"),
        ),
        (
            "modulus_family",
            J::str("p_n = 2^(64n) - 3 (odd; R = 2^(64n) = p_n + 3)"),
        ),
        (
            "forward_factor",
            J::str("R_n = 2^(64n); forward conversion equals (3*a) MOD p_n"),
        ),
        (
            "widths",
            J::arr(entries.iter().map(|e| e.json.clone()).collect()),
        ),
        ("dev_moduli_file", J::str("dev_moduli_tomont.ml")),
        (
            "dev_moduli_sha256",
            J::str(crate::tools::dev_corpus_common::sha256_text(&moduli_src)),
        ),
        ("dev_moduli_path", J::str("dev_moduli_tomont.ml")),
    ]);
    let manifest_path = out_dir.join("manifest.json");
    if let Err(e) = fs::write(
        &manifest_path,
        format!("{}\n", manifest.dumps_pretty(2, false, true)),
    ) {
        eprintln!("cannot write {}: {e}", manifest_path.display());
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
