//! Native port of `tools/dev_corpus_mod.py` (T11.131.6d).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::exact_int::ExactInt;
use crate::tools::dev_corpus_common::{
    big_decimal, big_from_u64, big_hex, big_is_odd, big_limbs_u64, big_mod, big_mod_mul, big_pow2,
    emit, json_histogram, parse_x86_disassembly, x86_layout, Ins, Rng,
};
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const WIDTHS: [usize; 3] = [4, 6, 8];
pub const C_VARIANTS: [u64; 2] = [1, 3];

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub n: usize,
    pub c: u64,
    pub name: String,
    pub modulus: ExactInt,
    pub b: ExactInt,
}

pub fn modulus_constants(n: usize, c: u64) -> Result<Spec, String> {
    let p = big_pow2((64 * n) as u64).sub(&big_from_u64(c));
    if !big_is_odd(&p) {
        return Err("internal: private modulus must be odd".to_string());
    }
    Ok(Spec {
        n,
        c,
        name: format!("n_dev_c{c}_n{n}"),
        modulus: p,
        b: big_pow2((64 * n) as u64),
    })
}

struct RegFile {
    m: Vec<String>,
    t: String,
    hi: String,
    tmp: String,
    tmp2: String,
    xp: String,
    callee: Vec<String>,
}

fn register_file(n: usize) -> Result<RegFile, String> {
    let pool = ["r8", "r9", "r10", "r11", "rbx", "r12", "r13", "r14"];
    if n > pool.len() {
        return Err("internal: accumulator pool too small".to_string());
    }
    Ok(RegFile {
        m: pool[..n].iter().map(|s| s.to_string()).collect(),
        t: "r15".to_string(),
        hi: "rbp".to_string(),
        tmp: "rax".to_string(),
        tmp2: "rdx".to_string(),
        xp: "rcx".to_string(),
        callee: ["rbx", "rbp", "r12", "r13", "r14", "r15"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    })
}

pub fn build_instructions(n: usize, c: u64) -> Result<Vec<Ins>, String> {
    let regs = register_file(n)?;
    let m = &regs.m;
    let t = &regs.t;
    let hi = &regs.hi;
    let tmp = &regs.tmp;
    let tmp2 = &regs.tmp2;
    let xp = &regs.xp;
    let mut ins = Vec::new();
    emit(
        &mut ins,
        "endbr64",
        "",
        "CET landing pad (trimmed from the code constant)",
    );
    for r in &regs.callee {
        emit(&mut ins, "push", r, "");
    }
    emit(
        &mut ins,
        "cmp",
        &format!("rsi, {n}"),
        "input length vs field width",
    );
    emit(&mut ins, "jb", "Lshort", "too short for the full reduction");
    emit(
        &mut ins,
        "sub",
        &format!("rsi, {n}"),
        "trim to the remaining digit count",
    );
    emit(&mut ins, "mov", &format!("{xp}, rdx"), "input pointer");
    for i in 0..n {
        let off = 8 * i;
        let mem = if off == 0 {
            format!("[{xp}+8*rsi]")
        } else {
            format!("[{xp}+8*rsi+0x{off:x}]")
        };
        emit(
            &mut ins,
            "mov",
            &format!("{}, {mem}", m[i]),
            &format!("top digit {i}"),
        );
    }
    emit(
        &mut ins,
        "add",
        &format!("{}, {c}", m[0]),
        "m += C (B^n - n)",
    );
    for i in 1..n {
        emit(&mut ins, "adc", &format!("{}, 0", m[i]), "carry");
    }
    emit(&mut ins, "sbb", &format!("{hi}, {hi}"), "mask = -carry");
    emit(&mut ins, "not", hi, "");
    emit(&mut ins, "and", &format!("{hi}, {c}"), "C iff m < n");
    emit(&mut ins, "sub", &format!("{}, {hi}", m[0]), "restore");
    for i in 1..n {
        emit(&mut ins, "sbb", &format!("{}, 0", m[i]), "restore borrow");
    }
    emit(&mut ins, "test", "rsi, rsi", "remaining digits");
    emit(&mut ins, "jz", "Lwriteback", "no digits left");
    emit(&mut ins, "Lloop:", "", "loop head");
    emit(
        &mut ins,
        "mov",
        &format!("{t}, {}", m[n - 1]),
        "t = shifted-out top limb",
    );
    for i in (1..n).rev() {
        emit(
            &mut ins,
            "mov",
            &format!("{}, {}", m[i], m[i - 1]),
            "accumulator <<= 64",
        );
    }
    emit(
        &mut ins,
        "mov",
        &format!("{}, [{xp}+8*rsi-0x8]", m[0]),
        "next digit",
    );
    emit(
        &mut ins,
        "xor",
        &format!("{hi}, {hi}"),
        "clear the fold carry",
    );
    if c == 1 {
        emit(&mut ins, "add", &format!("{}, {t}", m[0]), "fold t*C = t");
    } else {
        emit(&mut ins, "mov", &format!("{tmp}, {t}"), "t");
        emit(&mut ins, "mov", &format!("{tmp2}, {c}"), "C");
        emit(&mut ins, "mul", tmp2, "rdx:rax = t*C");
        emit(
            &mut ins,
            "add",
            &format!("{}, {tmp}", m[0]),
            "fold low(t*C)",
        );
        emit(
            &mut ins,
            "adc",
            &format!("{}, {tmp2}", m[1]),
            "fold high(t*C)",
        );
    }
    let start = if c == 1 { 1 } else { 2 };
    for i in start..n {
        emit(&mut ins, "adc", &format!("{}, 0", m[i]), "carry");
    }
    emit(&mut ins, "adc", &format!("{hi}, 0"), "fold carry h");
    if c == 1 {
        emit(&mut ins, "add", &format!("{}, {hi}", m[0]), "h*C = h");
    } else {
        emit(&mut ins, "mov", &format!("{tmp}, {hi}"), "h");
        emit(&mut ins, "imul", &format!("{tmp}, {tmp}, {c}"), "h*C");
        emit(&mut ins, "add", &format!("{}, {tmp}", m[0]), "absorb h*C");
    }
    for i in 1..n {
        emit(&mut ins, "adc", &format!("{}, 0", m[i]), "carry");
    }
    emit(&mut ins, "add", &format!("{}, {c}", m[0]), "w + C");
    for i in 1..n {
        emit(&mut ins, "adc", &format!("{}, 0", m[i]), "carry");
    }
    emit(&mut ins, "sbb", &format!("{hi}, {hi}"), "mask = -carry");
    emit(&mut ins, "not", hi, "");
    emit(&mut ins, "and", &format!("{hi}, {c}"), "C iff w < n");
    emit(&mut ins, "sub", &format!("{}, {hi}", m[0]), "restore");
    for i in 1..n {
        emit(&mut ins, "sbb", &format!("{}, 0", m[i]), "restore borrow");
    }
    emit(&mut ins, "dec", "rsi", "one fewer digit");
    emit(&mut ins, "jnz", "Lloop", "");
    emit(&mut ins, "jmp", "Lwriteback", "loop exhausted");
    emit(&mut ins, "Lshort:", "", "k < field width");
    emit(&mut ins, "mov", &format!("{xp}, rdx"), "input pointer");
    for r in m {
        emit(&mut ins, "xor", &format!("{r}, {r}"), "");
    }
    for i in 0..n - 1 {
        emit(&mut ins, "test", "rsi, rsi", "");
        emit(&mut ins, "jz", "Lwriteback", "");
        let off = 8 * i;
        let mem = if off == 0 {
            format!("[{xp}]")
        } else {
            format!("[{xp}+0x{off:x}]")
        };
        emit(
            &mut ins,
            "mov",
            &format!("{}, {mem}", m[i]),
            &format!("digit {i}"),
        );
        emit(&mut ins, "dec", "rsi", "");
    }
    emit(&mut ins, "jmp", "Lwriteback", "");
    emit(&mut ins, "Lwriteback:", "", "writeback");
    for i in 0..n {
        let off = 8 * i;
        let mem = if off == 0 {
            "[rdi]".to_string()
        } else {
            format!("[rdi+0x{off:x}]")
        };
        emit(
            &mut ins,
            "mov",
            &format!("{mem}, {}", m[i]),
            &format!("result limb {i}"),
        );
    }
    for r in regs.callee.iter().rev() {
        emit(&mut ins, "pop", r, "");
    }
    emit(&mut ins, "ret", "", "");
    Ok(ins)
}

pub fn render_assembly(symbol: &str, spec: &Spec, ins: &[Ins]) -> String {
    let n = spec.n;
    let c = spec.c;
    let mut lines = vec![
        "// Private synthesised digit-serial variable-length mod corpus.".to_string(),
        "// XCII.598: generated by tools/dev_corpus_mod.py (do not edit by hand).".to_string(),
        "//".to_string(),
        format!("// z[0..{}] := x MOD {}", n - 1, spec.name),
        format!(
            "// with {} = 2^{} - {c}, B^L == {c} (mod n).",
            spec.name,
            64 * n
        ),
        "//".to_string(),
        "// ABI (System V): rdi = z, rsi = k, rdx = x.".to_string(),
        "// x has k 64-bit limbs; k may be below, at or above the field width.".to_string(),
        String::new(),
        ".intel_syntax noprefix".to_string(),
        ".text".to_string(),
        ".balign 16".to_string(),
        format!(".globl {symbol}"),
        format!(".type {symbol}, @function"),
        format!("{symbol}:"),
    ];
    for (mnemonic, operands, note) in ins {
        if mnemonic.ends_with(':') {
            lines.push(mnemonic.clone());
            continue;
        }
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

pub fn render_query(spec: &Spec, symbol: &str, entry: usize, span: usize, end: usize) -> String {
    let n = spec.n;
    format!(
        "`!z k x n pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = word (pc + 0x{entry:x}) /\\\n                  C_ARGUMENTS [z; k; x] s /\\\n                  bignum_from_memory (x,val k) s = n)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  bignum_from_memory (z,{n}) s = n MOD {name})\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n                         R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name
    )
}

pub fn render_moduli(specs: &[Spec]) -> String {
    use crate::tools::dev_corpus_mod_text::{MODULI_EXT, MODULI_FIXED_SUFFIX, MODULI_PREFIX};
    let mut out = String::new();
    out.push_str(MODULI_PREFIX);
    if !specs.is_empty() {
        let defs: Vec<String> = specs
            .iter()
            .map(|s| {
                format!(
                    "let {} = new_definition `{} = {}`;;",
                    s.name,
                    s.name,
                    big_decimal(&s.modulus)
                )
            })
            .collect();
        out.push_str(&defs.join("\n"));
        out.push('\n');
    }
    out.push_str(MODULI_FIXED_SUFFIX);
    out.push_str(MODULI_EXT);
    out
}

#[derive(Debug, Clone)]
pub struct Routine {
    pub n: usize,
    pub c: u64,
    pub symbol: String,
    pub modulus: ExactInt,
    pub object: String,
    pub json: J,
}

pub fn emit_spec(spec: &Spec, out_dir: &Path) -> Result<Routine, String> {
    let n = spec.n;
    let c = spec.c;
    let symbol = format!("bignum_mod_varlen_dev_c{c}_n{n}");
    let ins = build_instructions(n, c)?;
    let source = render_assembly(&symbol, spec, &ins);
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
    if decoded.last().map(|s| s.mnemonic.as_str()) != Some("ret") {
        return Err(format!("{symbol}: final instruction is not ret"));
    }
    let layout = x86_layout(&decoded, "x86: no ret")?;
    let query = render_query(spec, &symbol, layout.entry, layout.span, layout.end);
    let q_path = out_dir.join(format!("query_{symbol}.txt"));
    fs::write(&q_path, &query).map_err(|e| format!("cannot write {}: {e}", q_path.display()))?;
    let entry = J::obj(vec![
        ("n", J::int(n as i64)),
        ("C", J::int(c as i64)),
        ("symbol", J::str(&symbol)),
        ("modulus_name", J::str(&spec.name)),
        ("modulus_decimal", J::str(big_decimal(&spec.modulus))),
        ("modulus_hex", J::str(big_hex(&spec.modulus))),
        ("B", J::str(big_decimal(&spec.b))),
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
        ("object", J::str(format!("{symbol}.o"))),
        (
            "object_sha256",
            J::str(sha256::hex_file(&o_path).map_err(|e| e.to_string())?),
        ),
        (
            "object_bytes",
            J::int(fs::metadata(&o_path).map_err(|e| e.to_string())?.len() as i64),
        ),
        (
            "theorem",
            J::str(format!("{}_CORRECT", symbol.to_uppercase())),
        ),
        (
            "exec_name",
            J::str(format!("{}_EXEC", symbol.to_uppercase())),
        ),
        ("mc_name", J::str(format!("{symbol}_mc"))),
        ("code_entry", J::int(layout.entry as i64)),
        ("exit_offset", J::int(layout.end as i64)),
        ("code_span", J::int(layout.span as i64)),
        ("executed", J::int(layout.executed as i64)),
        ("instruction_count", J::int(ins.len() as i64)),
        ("disasm_instruction_count", J::int(decoded.len() as i64)),
    ]);
    Ok(Routine {
        n,
        c,
        symbol,
        modulus: spec.modulus.clone(),
        object: format!("bignum_mod_varlen_dev_c{c}_n{n}.o"),
        json: entry,
    })
}

fn write_vectors(
    path: &Path,
    n: usize,
    p: &ExactInt,
    trials: usize,
    rng: &mut Rng,
) -> Result<usize, String> {
    let mut lengths: Vec<usize> = vec![0, 1, n - 1, n, n + 1, 2 * n - 1, 2 * n, 3 * n + 1];
    lengths.retain(|k| *k <= usize::MAX);
    let mut cases: Vec<(usize, ExactInt)> = Vec::new();
    let repeat = (trials / (lengths.len() * 2)).max(1);
    for k in &lengths {
        for _ in 0..repeat {
            let width = 64 * *k;
            let value = if width == 0 {
                ExactInt::zero()
            } else {
                rng.getrandbits(width as u64)
            };
            cases.push((*k, value));
        }
    }
    while cases.len() < trials {
        let k = rng.rand_below_u64((3 * n + 2) as u64) as usize;
        let width = 64 * k;
        let value = if width == 0 {
            ExactInt::zero()
        } else {
            rng.getrandbits(width as u64)
        };
        cases.push((k, value));
    }
    for k in &lengths {
        let width_mask = big_pow2((64 * *k) as u64).sub(&big_from_u64(1));
        for value in [ExactInt::zero(), ExactInt::one(), width_mask.clone()] {
            cases.push((*k, value.floor_mod(&big_pow2((64 * *k) as u64))));
        }
    }
    let mut blob: Vec<u8> = Vec::new();
    blob.extend_from_slice(&(cases.len() as u64).to_le_bytes());
    for (k, value) in &cases {
        blob.extend_from_slice(&(*k as u64).to_le_bytes());
        for limb in big_limbs_u64(value, *k) {
            blob.extend_from_slice(&limb.to_le_bytes());
        }
        let exp = big_mod(value, p);
        for limb in big_limbs_u64(&exp, n) {
            blob.extend_from_slice(&limb.to_le_bytes());
        }
    }
    fs::write(path, &blob).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(cases.len())
}

pub fn selfcheck(entries: &[Routine], out_dir: &Path, workdir: &Path, trials: usize) -> i32 {
    let mut rng = Rng::new(598);
    if let Err(e) = fs::create_dir_all(workdir) {
        eprintln!("{e}");
        return 1;
    }
    let mut stats: Vec<usize> = Vec::new();
    for e in entries {
        let vec_path = workdir.join(format!("{}.vec", e.symbol));
        match write_vectors(&vec_path, e.n, &e.modulus, trials, &mut rng) {
            Ok(count) => stats.push(count),
            Err(err) => {
                eprintln!("{err}");
                return 1;
            }
        }
    }
    let mut lines: Vec<String> = vec![
        "#include <stdint.h>".to_string(),
        "#include <stdio.h>".to_string(),
        "#include <stdlib.h>".to_string(),
        "#include <string.h>".to_string(),
        "typedef void (*fn_t)(uint64_t *, uint64_t, const uint64_t *);".to_string(),
    ];
    for e in entries {
        lines.push(format!(
            "extern void {}(uint64_t *, uint64_t, const uint64_t *);",
            e.symbol
        ));
    }
    lines.push("struct ent { const char *name; uint64_t n; fn_t fn; };".to_string());
    lines.push("static struct ent tab[] = {".to_string());
    for e in entries {
        lines.push(format!("  {{\"{}\", {}, {}}},", e.symbol, e.n, e.symbol));
    }
    lines.push("};".to_string());
    lines.push(
        "int main(int argc, char **argv) {\n  const uint64_t GUARD = 0xDEADBEEFCAFEBABEULL;\n  if (argc < 2) { fprintf(stderr, \"usage\\n\"); return 2; }\n  int rc = 0;\n  for (size_t t = 0; t < sizeof(tab)/sizeof(tab[0]); t++) {\n    char path[4096];\n    snprintf(path, sizeof path, \"%s/%s.vec\", argv[1], tab[t].name);\n    FILE *f = fopen(path, \"rb\");\n    if (!f) { perror(path); return 2; }\n    uint64_t count;\n    if (fread(&count, 8, 1, f) != 1) { return 2; }\n    uint64_t n = tab[t].n, cap = 3*n+8;\n    uint64_t *x = malloc((cap+1)*8), *exp = malloc(n*8);\n    uint64_t *z = malloc((n+2)*8), *xin = malloc((cap+1)*8);\n    uint64_t fail = 0, ok = 0;\n    for (uint64_t c = 0; c < count; c++) {\n      uint64_t k;\n      if (fread(&k, 8, 1, f) != 1 || k > cap) { return 2; }\n      for (uint64_t i = 0; i < k; i++) if (fread(&x[i], 8, 1, f) != 1) return 2;\n      for (uint64_t i = 0; i < n; i++) if (fread(&exp[i], 8, 1, f) != 1) return 2;\n      memcpy(xin, x, k*8);\n      for (uint64_t i = 0; i < n+2; i++) z[i] = GUARD;\n      tab[t].fn(z, k, x);\n      int good = 1;\n      for (uint64_t i = 0; i < n; i++) if (z[i] != exp[i]) good = 0;\n      for (uint64_t i = 0; i < k; i++) if (x[i] != xin[i]) good = 0;\n      for (uint64_t i = n; i < n+2; i++) if (z[i] != GUARD) good = 0;\n      if (good) ok++; else { if (!fail) fprintf(stderr, \"FAIL %s case=%llu k=%llu\\n\", tab[t].name, (unsigned long long)c, (unsigned long long)k); fail++; }\n    }\n    printf(\"%s n=%llu cases=%llu ok=%llu\\n\", tab[t].name, (unsigned long long)n, (unsigned long long)count, (unsigned long long)ok);\n    if (fail) rc = 1;\n    free(x); free(exp); free(z); free(xin); fclose(f);\n  }\n  return rc;\n}"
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
    let _ = stats;
    print!("{}", output.stdout_lossy());
    eprint!("{}", output.stderr_lossy());
    output.exit_code.unwrap_or(1)
}

enum Args {
    Help,
    Run {
        out: PathBuf,
        trials: usize,
        workdir: PathBuf,
        selfcheck: bool,
        no_assemble: bool,
    },
}

fn parse_args(argv: &[String]) -> Result<Args, (i32, String)> {
    let root = repo_root();
    let mut out = root.join("research/dev-corpus/mod");
    let mut trials: usize = 5000;
    let mut workdir = root.join(".bench/xcii598");
    let mut selfcheck = false;
    let mut no_assemble = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--selfcheck" => {
                selfcheck = true;
                i += 1;
            }
            "--no-assemble" => {
                no_assemble = true;
                i += 1;
            }
            "-h" | "--help" => return Ok(Args::Help),
            "--trials" | "--out" | "--workdir" => {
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
                    _ => workdir = PathBuf::from(value),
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
                } else if let Some(value) = other.strip_prefix("--workdir=") {
                    workdir = PathBuf::from(value);
                    i += 1;
                } else {
                    return Err((2, format!("unrecognized arguments: {other}")));
                }
            }
        }
    }
    Ok(Args::Run {
        out,
        trials,
        workdir,
        selfcheck,
        no_assemble,
    })
}

pub fn run_cli(argv: &[String]) -> i32 {
    let (out_dir, trials, workdir, run_selfcheck, no_assemble) = match parse_args(argv) {
        Ok(Args::Help) => {
            println!("usage: dev_corpus_mod [--out DIR] [--trials N] [--workdir DIR] [--selfcheck] [--no-assemble]");
            return 0;
        }
        Ok(Args::Run {
            out,
            trials,
            workdir,
            selfcheck,
            no_assemble,
        }) => (out, trials, workdir, selfcheck, no_assemble),
        Err((code, message)) => {
            eprintln!("dev_corpus_mod: error: {message}");
            return code;
        }
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("dev_corpus_mod: {e}");
        return 1;
    }
    let specs: Vec<Spec> = match WIDTHS
        .iter()
        .flat_map(|n| C_VARIANTS.iter().map(move |c| (*n, *c)))
        .map(|(n, c)| modulus_constants(n, c))
        .collect()
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut entries = Vec::new();
    for spec in &specs {
        if no_assemble {
            eprintln!("--no-assemble is not supported: the query needs the object layout");
            return 1;
        }
        match emit_spec(spec, &out_dir) {
            Ok(e) => entries.push(e),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let moduli = render_moduli(&specs);
    if let Err(e) = fs::write(out_dir.join("dev_moduli_mod.ml"), &moduli) {
        eprintln!("{e}");
        return 1;
    }
    let manifest = J::obj(vec![
        (
            "task",
            J::str("XCII.598 private digit-serial variable-length mod corpus"),
        ),
        (
            "scheme",
            J::str("one initial conditional subtraction of the top n digits, then a digit-serial loop: shift, fold the top limb t as t*C (B^n == C), fold the fold carry h as h*C, one mask-restored conditional subtraction"),
        ),
        (
            "modulus_family",
            J::str("n = 2^(64L) - C with C in {1,3} (odd), B^L == C (mod n)"),
        ),
        (
            "invariant",
            J::str("at the loop head with c digits left, bignum(z,n) = (x DIV 2^(64*c)) MOD n"),
        ),
        (
            "routines",
            J::arr(entries.iter().map(|e| e.json.clone()).collect()),
        ),
    ]);
    if let Err(e) = fs::write(
        out_dir.join("manifest.json"),
        format!("{}\n", manifest.dumps_pretty(2, false, true)),
    ) {
        eprintln!("{e}");
        return 1;
    }
    println!("L C  modulus              object_sha256                                                     instr exec exit span");
    for e in &entries {
        let hash = e
            .json
            .get("object_sha256")
            .and_then(|v| match v {
                J::Str(s) => Some(s.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let instr = e
            .json
            .get("instruction_count")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exec = e
            .json
            .get("executed")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let exit = e
            .json
            .get("exit_offset")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let span = e
            .json
            .get("code_span")
            .and_then(|v| match v {
                J::Int(i) => Some(*i),
                _ => None,
            })
            .unwrap_or(0);
        let hex = crate::tools::dev_corpus_common::big_hex_digits(&e.modulus);
        println!(
            "{} {}  0x{:<16}  {}  {:4} {:4} 0x{:03x} 0x{:03x}",
            e.n, e.c, hex, hash, instr, exec, exit, span
        );
    }
    if run_selfcheck {
        return selfcheck(&entries, &out_dir, &workdir, trials);
    }
    0
}
